//! The root file system: the initramfs unpacked into an in-memory tree, and
//! the path walk over it.
//!
//! `unpack` parses the newc cpio archive QEMU was given with `-initrd` and
//! builds a tree of [`Node`]s (directories, regular files, symlinks and
//! character devices) keeping the archive's modes, owners and mtimes.
//! `lookup` walks a path from `/`, resolving `.`, `..` and symlinks the way
//! Linux does. This is the seed of the VFS in DESIGN.md; open files, fd
//! tables and tmpfs come with the tasks that need them.

use alloc::collections::BTreeMap;
use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

/// Type bits, as in Linux's `stat.h`.
pub const S_IFMT: u32 = 0o170000;
pub const S_IFDIR: u32 = 0o040000;
pub const S_IFREG: u32 = 0o100000;
pub const S_IFCHR: u32 = 0o020000;
pub const S_IFLNK: u32 = 0o120000;

/// What an inode knows about itself, as the archive recorded it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Meta {
    /// Full mode, including the file-type bits (S_IFDIR &c).
    pub mode: u32,
    pub uid: u32,
    pub gid: u32,
    /// Seconds since the epoch, as the archive stored them.
    pub mtime: u64,
}

/// A node of the unpacked tree.
pub enum Node {
    Dir { meta: Meta, children: BTreeMap<String, Node> },
    File { meta: Meta, data: Vec<u8> },
    Symlink { meta: Meta, target: Vec<u8> },
    ChrDev { meta: Meta, major: u32, minor: u32 },
}

impl Node {
    pub fn meta(&self) -> Meta {
        match self {
            Node::Dir { meta, .. } | Node::File { meta, .. } | Node::Symlink { meta, .. } | Node::ChrDev { meta, .. } => *meta,
        }
    }

    /// The file type bits (S_IFMT) of this node's mode.
    pub fn kind(&self) -> u32 {
        self.meta().mode & S_IFMT
    }

    /// The bytes of a regular file, if this is one.
    pub fn as_file(&self) -> Option<&[u8]> {
        match self {
            Node::File { data, .. } => Some(data),
            _ => None,
        }
    }

    /// The bytes a symlink points at, if this is one.
    pub fn as_symlink(&self) -> Option<&[u8]> {
        match self {
            Node::Symlink { target, .. } => Some(target),
            _ => None,
        }
    }

    /// `(major, minor)` of a character device, if this is one.
    pub fn as_chrdev(&self) -> Option<(u32, u32)> {
        match self {
            Node::ChrDev { major, minor, .. } => Some((*major, *minor)),
            _ => None,
        }
    }

    fn dir_mut(&mut self) -> Option<&mut BTreeMap<String, Node>> {
        match self {
            Node::Dir { children, .. } => Some(children),
            _ => None,
        }
    }
}

/// The root of the unpacked initramfs.
pub struct Root {
    pub node: Node,
    /// How many archive entries became nodes (directories a nested path made
    /// implicitly are not counted).
    pub entries: usize,
}

/// Why `unpack` refused an archive.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum UnpackError {
    /// The first bytes are not a `070701` header.
    BadMagic,
    /// A header field was not eight hex digits, or a length did not add up.
    BadHeader,
    /// The archive ran out of bytes mid-entry.
    Truncated,
    /// A path could not be inserted (empty name, or a name collided with a
    /// non-directory).
    BadPath,
}

const NEWC_MAGICLEN: usize = 6;
const NEWC_HDRLEN: usize = 110; // "070701" + 11 x 8 hex digits

fn align4(n: usize) -> usize {
    (n + 3) & !3
}

fn hex8(b: &[u8]) -> Option<u32> {
    let mut v = 0u32;
    for &c in b {
        let d = match c {
            b'0'..=b'9' => (c - b'0') as u32,
            b'a'..=b'f' => (c - b'a' + 10) as u32,
            b'A'..=b'F' => (c - b'A' + 10) as u32,
            _ => return None,
        };
        v = v.checked_mul(16)?.checked_add(d)?;
    }
    Some(v)
}

/// Parse a newc cpio archive and build the tree. Stops at the `TRAILER!!!`
/// entry; anything after it is ignored.
pub fn unpack(initrd: Option<&[u8]>) -> Result<Option<Root>, UnpackError> {
    let Some(data) = initrd else { return Ok(None) };
    let mut root = Node::Dir {
        meta: Meta { mode: S_IFDIR | 0o755, uid: 0, gid: 0, mtime: 0 },
        children: BTreeMap::new(),
    };
    let mut entries = 0;
    let mut pos = 0;
    loop {
        if pos + NEWC_HDRLEN > data.len() {
            return Err(if pos == 0 { UnpackError::BadMagic } else { UnpackError::Truncated });
        }
        if &data[pos..pos + NEWC_MAGICLEN] != b"070701" {
            return Err(if pos == 0 { UnpackError::BadMagic } else { UnpackError::BadHeader });
        }
        let mut f = [0u32; 13];
        for (i, slot) in f.iter_mut().enumerate() {
            let at = pos + NEWC_MAGICLEN + i * 8;
            *slot = hex8(&data[at..at + 8]).ok_or(UnpackError::BadHeader)?;
        }
        // newc fields: ino, mode, uid, gid, nlink, mtime, filesize, devmajor,
        // devminor, rdevmajor, rdevminor, namesize, check.
        let [_ino, mode, uid, gid, _nlink, mtime, filesize, _devmajor, _devminor, rdevmajor, rdevminor, namesize, _check] = f;
        if namesize == 0 {
            return Err(UnpackError::BadHeader);
        }
        let name_at = pos + NEWC_HDRLEN;
        let name_end = name_at.checked_add(namesize as usize).ok_or(UnpackError::BadHeader)?;
        if name_end > data.len() {
            return Err(UnpackError::Truncated);
        }
        let named = &data[name_at..name_end];
        if *named.last().ok_or(UnpackError::BadHeader)? != 0 {
            return Err(UnpackError::BadHeader); // names are NUL-terminated
        }
        let name = core::str::from_utf8(&named[..named.len() - 1]).map_err(|_| UnpackError::BadPath)?;
        // The name is NUL-padded so that header+name ends on a 4-byte boundary.
        let data_at = align4(pos + NEWC_HDRLEN + namesize as usize);
        let data_end = data_at.checked_add(filesize as usize).ok_or(UnpackError::Truncated)?;
        if data_end > data.len() {
            return Err(UnpackError::Truncated);
        }
        let body = &data[data_at..data_end];
        pos = align4(data_end);

        if name == "TRAILER!!!" {
            break;
        }
        insert(&mut root, name, mode, uid, gid, mtime as u64, body, rdevmajor, rdevminor)?;
        entries += 1;
    }
    Ok(Some(Root { node: root, entries }))
}

/// Put one archive entry into the tree, making parent directories as needed.
fn insert(root: &mut Node, name: &str, mode: u32, uid: u32, gid: u32, mtime: u64, body: &[u8], rdevmajor: u32, rdevminor: u32) -> Result<(), UnpackError> {
    let parts: Vec<&str> = name.split('/').filter(|p| !p.is_empty() && *p != ".").collect();
    if parts.is_empty() {
        return Err(UnpackError::BadPath);
    }
    let meta = Meta { mode, uid, gid, mtime };
    let node = match mode & S_IFMT {
        S_IFDIR => Node::Dir { meta, children: BTreeMap::new() },
        S_IFREG => Node::File { meta, data: body.to_vec() },
        S_IFLNK => Node::Symlink { meta, target: body.to_vec() },
        S_IFCHR => Node::ChrDev { meta, major: rdevmajor, minor: rdevminor },
        // S_IFIFO, S_IFSOCK and friends: keep them as empty files; the VFS
        // tasks that need them will grow real support.
        _ => Node::File { meta, data: body.to_vec() },
    };
    let mut cur = root;
    for (i, part) in parts.iter().enumerate() {
        let children = cur.dir_mut().ok_or(UnpackError::BadPath)?;
        if i + 1 == parts.len() {
            children.insert(String::from(*part), node);
            return Ok(());
        }
        cur = children.entry(String::from(*part)).or_insert_with(|| Node::Dir {
            meta: Meta { mode: S_IFDIR | 0o755, uid, gid, mtime },
            children: BTreeMap::new(),
        });
    }
    Ok(())
}

/// How many symlink hops `lookup` allows before giving up (Linux: 40).
const MAX_SYMLINKS: usize = 40;

/// Walk `path` from the root, resolving `.`, `..` and symlinks. Returns the
/// node, or `None` when the path does not exist, a component that is not the
/// last one is not a directory (ENOTDIR), or a symlink loop / over-long chain
/// was hit. The empty path (or `/`) is the root; `..` at the root stays at
/// the root, like Linux (`/..` is `/`).
pub fn lookup<'a>(root: &'a Node, path: &'a str) -> Option<&'a Node> {
    // The directory chain we are in, bottom = root; the last entry is "where
    // we are", so `..` pops it -- but only when what is on top is a directory.
    let mut stack: Vec<&'a Node> = vec![root];
    // Components still to resolve; a symlink's target is spliced in front.
    let mut work: Vec<&'a str> = path.split('/').filter(|p| !p.is_empty() && *p != ".").collect();
    // A trailing slash makes the final component a directory requirement
    // (`/file/` is ENOTDIR on Linux), even through a symlink.
    let need_dir = path.ends_with('/');
    let mut symlinks = 0;

    while let Some(comp) = work.first().copied() {
        work.remove(0);
        if comp == ".." {
            // `..` steps up a directory: the component we are leaving must be
            // one, exactly as the kernel's walk requires (ENOTDIR otherwise).
            // At the root there is nothing above, and `..` stays there (Linux:
            // `realpath /..` is `/`).
            if !matches!(stack[stack.len() - 1], Node::Dir { .. }) {
                return None;
            }
            if stack.len() > 1 {
                stack.pop();
            }
            continue;
        }
        let children = match stack.last()? {
            Node::Dir { children, .. } => children,
            _ => return None,
        };
        let node: &'a Node = match children.get(comp) {
            Some(n) => n,
            None => return None,
        };
        if let Node::Symlink { target, .. } = node {
            symlinks += 1;
            if symlinks > MAX_SYMLINKS {
                return None;
            }
            let target = core::str::from_utf8(target).ok()?;
            if target.starts_with('/') {
                stack.clear();
                stack.push(root);
            }
            let mut parts: Vec<&'a str> = target.split('/').filter(|p| !p.is_empty() && *p != ".").collect();
            parts.extend_from_slice(&work);
            work = parts;
            // The trailing-slash requirement belongs to the FINAL resolved
            // component, so it survives a symlink expansion with leftover work:
            // with link -> dir and dir/x a regular file, `/link/x/` is ENOTDIR
            // on Linux while `/link/x` resolves to the file and `/link/sub/`
            // to the directory. The check below only fires once `work` is
            // empty, so intermediate components are unaffected.
            continue;
        }
        if need_dir && work.is_empty() {
            // Last component with a trailing slash: it must be a directory.
            if !matches!(node, Node::Dir { .. }) {
                return None; // ENOTDIR: `/file/`
            }
            return Some(node);
        }
        stack.push(node);
    }
    stack.last().copied()
}

/// Read a regular file's bytes by path (following symlinks like `lookup`).
pub fn read_path<'a>(root: &'a Node, path: &'a str) -> Option<&'a [u8]> {
    lookup(root, path)?.as_file()
}

/// One synthetic newc entry, for the self-test.
fn synth(name: &str, mode: u32, uid: u32, gid: u32, mtime: u64, data: &[u8], rdev: (u32, u32)) -> Vec<u8> {
    let nb = name.len() + 1;
    let data_at = align4(NEWC_HDRLEN + nb);
    let mut out = Vec::new();
    out.extend_from_slice(format!("070701{:08x}{:08x}{:08x}{:08x}{:08x}{:08x}{:08x}{:08x}{:08x}{:08x}{:08x}{:08x}{:08x}",
        1, mode, uid, gid, 1, mtime, data.len(), 0, 0, rdev.0, rdev.1, nb, 0).as_bytes());
    out.extend_from_slice(name.as_bytes());
    out.push(0);
    out.extend_from_slice(&[0; 3][..data_at - (NEWC_HDRLEN + nb)]);
    out.extend_from_slice(data);
    out.extend_from_slice(&[0; 3][..(4 - (data_at + data.len()) % 4) % 4]);
    out
}

/// Boot-time proof that the initramfs became a usable tree: unpack it, then
/// walk it the way `/init` and the syscalls will. Prints one line per check
/// and returns how many passed.
pub fn selftest(initrd: Option<&[u8]>) -> usize {
    use crate::println;
    let mut pass = 0;
    let check = |ok: bool, what: &str, pass: &mut usize| {
        if ok {
            *pass += 1;
        }
        println!("rustkernel: fs: {what} {}", if ok { "ok" } else { "FAIL" });
    };

    // --- the parser keeps modes, owners, mtimes and device numbers ----------
    // (a synthetic archive, so this does not depend on what the loader gave)
    let mut arc: Vec<u8> = Vec::new();
    arc.extend(synth("t", S_IFDIR | 0o755, 0, 0, 0, b"", (0, 0)));
    arc.extend(synth("t/dir", S_IFDIR | 0o700, 1000, 2000, 0x61b8_cafe, b"", (0, 0)));
    arc.extend(synth("t/dir/f", S_IFREG | 0o640, 1000, 2000, 0x61b8_cafe, b"meta\n", (0, 0)));
    arc.extend(synth("t/link", S_IFLNK | 0o777, 0, 0, 0, b"dir/f", (0, 0)));
    arc.extend(synth("t/dlink", S_IFLNK | 0o777, 0, 0, 0, b"dir", (0, 0)));
    arc.extend(synth("t/chr", S_IFCHR | 0o600, 0, 0, 0, b"", (1, 3)));
    arc.extend(synth("TRAILER!!!", 0, 0, 0, 0, b"", (0, 0)));
    let synth_ok = match unpack(Some(&arc)) {
        Ok(Some(r)) => {
            lookup(&r.node, "/t/dir/f").map(|n| n.meta()) == Some(Meta { mode: S_IFREG | 0o640, uid: 1000, gid: 2000, mtime: 0x61b8_cafe })
                && read_path(&r.node, "/t/link") == Some(&b"meta\n"[..])
                && lookup(&r.node, "/t/chr").and_then(|n| n.as_chrdev()) == Some((1, 3))
                && r.entries == 6
        }
        _ => false,
    };
    check(synth_ok, "newc parser (modes/owners/mtimes/rdev)", &mut pass);

    // --- trailing slash through a symlink, and `..` at the root ----------------
    // As on Linux: with dlink -> dir, `/dlink/f/` (f a regular file) is
    // ENOTDIR, `/dlink/f` is the file and `/dlink/` is the directory; a
    // trailing slash through a link to a regular file (`/link/`) is ENOTDIR;
    // and `/..` resolves to the root, not to an error.
    let slash_ok = match unpack(Some(&arc)) {
        Ok(Some(r)) => lookup(&r.node, "/t/dlink/").map(|n| n.kind()) == Some(S_IFDIR)
            && lookup(&r.node, "/t/dlink/f").map(|n| n.kind()) == Some(S_IFREG)
            && lookup(&r.node, "/t/dlink/f/").is_none()
            && lookup(&r.node, "/t/link/").is_none()
            && lookup(&r.node, "/..").map(|n| n.kind()) == Some(S_IFDIR)
            && lookup(&r.node, "/t/..").map(|n| n.kind()) == Some(S_IFDIR),
        _ => false,
    };
    check(slash_ok, "trailing slash via symlink, .. at root", &mut pass);

    // --- unpack the real initramfs -------------------------------------------
    let root = match unpack(initrd) {
        Ok(Some(r)) => r,
        Ok(None) => {
            println!("rustkernel: fs: no initrd, nothing to unpack");
            return pass;
        }
        Err(e) => {
            println!("rustkernel: fs: unpack failed: {e:?}");
            return pass;
        }
    };
    println!("rustkernel: fs: unpacked {} entries from the initramfs", root.entries);

    // --- the fixture tree the checks use --------------------------------------
    let have = |p: &str| lookup(&root.node, p).is_some();
    let tree_ok = have("/init")
        && have("/dev")
        && have("/dev/null")
        && have("/dev/console")
        && have("/fixture/a.txt")
        && have("/fixture/b.bin")
        && have("/fixture/empty")
        && have("/fixture/link")
        && have("/fixture/dir/x")
        && have("/fixture/dir/y")
        && have("/fixture/dir/sub")
        && have("/scratch")
        && have("/tmp");
    check(tree_ok, "fixture tree", &mut pass);

    // --- modes and device nodes on the real tree ------------------------------
    let meta_ok = lookup(&root.node, "/tmp").map(|n| n.meta().mode & 0o7777 == 0o1777).unwrap_or(false)
        && lookup(&root.node, "/fixture/dir/sub").map(|n| n.meta().mode & 0o7777 == 0o700).unwrap_or(false)
        && lookup(&root.node, "/dev/null").and_then(|n| n.as_chrdev()) == Some((1, 3))
        && lookup(&root.node, "/dev/console").and_then(|n| n.as_chrdev()) == Some((5, 1));
    check(meta_ok, "modes/devices on the real tree", &mut pass);

    // --- file contents ----------------------------------------------------------
    let a = b"hello, rustkernel\n".repeat(5);
    let data_ok = read_path(&root.node, "/fixture/a.txt") == Some(a.as_slice())
        && read_path(&root.node, "/fixture/empty") == Some(&[][..])
        && read_path(&root.node, "/fixture/b.bin").map(|d| d.len() == 256 && d[255] == 255).unwrap_or(false);
    check(data_ok, "file contents", &mut pass);

    // --- path walk: ., .. and symlinks -------------------------------------------
    // Like Linux name resolution, `lookup` resolves symlinks in every
    // component, including the last (readlink/lstat will want a nofollow
    // variant later).
    let walk_ok = lookup(&root.node, "/./fixture//dir/./x").map(|n| n.kind()) == Some(S_IFREG)
        && lookup(&root.node, "/fixture/dir/../a.txt").map(|n| n.kind()) == Some(S_IFREG)
        && lookup(&root.node, "/fixture/dir/sub/..").map(|n| n.kind()) == Some(S_IFDIR)
        // /fixture/link -> a.txt: resolves to the regular file, not the link
        && lookup(&root.node, "/fixture/link").map(|n| n.kind()) == Some(S_IFREG)
        && read_path(&root.node, "/fixture/link") == read_path(&root.node, "/fixture/a.txt")
        // ENOTDIR cases, like Linux: `..` cannot step out of a non-directory,
        // and a trailing slash on a regular file is not a directory either
        && lookup(&root.node, "/fixture/link/../dir/y").is_none()
        && lookup(&root.node, "/fixture/a.txt/..").is_none()
        && lookup(&root.node, "/fixture/a.txt/").is_none()
        && lookup(&root.node, "/fixture/link/").is_none()
        && lookup(&root.node, "/fixture/dir/sub/").map(|n| n.kind()) == Some(S_IFDIR)
        // `..` at the root stays at the root, like Linux (`realpath /..`)
        && lookup(&root.node, "/..").map(|n| n.kind()) == Some(S_IFDIR)
        && lookup(&root.node, "/fixture/..").map(|n| n.kind()) == Some(S_IFDIR)
        && read_path(&root.node, "/nonexistent").is_none()
        && read_path(&root.node, "/fixture/a.txt/nope").is_none();
    check(walk_ok, "path walk (., .., symlinks)", &mut pass);

    pass
}