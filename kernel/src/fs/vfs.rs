//! The VFS: inodes and dentries over the unpacked initramfs tree, a writable
//! tmpfs for it (create, unlink, mkdir), a `File` trait, open file descriptions
//! with offsets and flags, and a per-process fd table. `/dev/console`,
//! `/dev/null` and `/dev/zero` are device files.
//!
//! Inodes are reference-counted and internally mutable (`Rc<RefCell<Inode>>`),
//! so the tree can be grown after the initramfs is unpacked and several open
//! file descriptions can share one inode.

use alloc::{
    collections::BTreeMap,
    rc::Rc,
    string::{String, ToString},
    vec,
    vec::Vec,
};
use core::cell::RefCell;

use super::Node;
use crate::syscall::errno::*;

// File-type bits (S_IFMT), matching fs/mod.rs.
pub const S_IFSOCK: u32 = 0o140000;
pub const S_IFLNK: u32 = 0o120000;
pub const S_IFREG: u32 = 0o100000;
pub const S_IFBLK: u32 = 0o060000;
pub const S_IFDIR: u32 = 0o040000;
pub const S_IFCHR: u32 = 0o020000;
pub const S_IFIFO: u32 = 0o010000;

/// Open flags this VFS understands (the low bits Linux passes to `open`).
pub const O_RDONLY: u32 = 0o0;
pub const O_WRONLY: u32 = 0o1;
pub const O_RDWR: u32 = 0o2;
pub const O_CREAT: u32 = 0o100;
pub const O_EXCL: u32 = 0o200;
pub const O_TRUNC: u32 = 0o1000;
pub const O_APPEND: u32 = 0o2000;
pub const O_NONBLOCK: u32 = 0o4000;
pub const O_CLOEXEC: u32 = 0o2000000;
pub const O_DIRECTORY: u32 = 0o200000;
pub const O_NOFOLLOW: u32 = 0o400000;
pub const O_LARGEFILE: u32 = 0o100000;
pub const O_PATH: u32 = 0o10000000;

/// A character device the VFS knows how to read and write.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CharDev {
    Console,
    Null,
    Zero,
    /// An unhandled device node from the archive (major, minor).
    Raw(u32, u32),
}

impl CharDev {
    /// The (major, minor) numbers Linux reports in st_rdev.
    pub fn dev(&self) -> (u32, u32) {
        match self {
            CharDev::Console => (5, 1),
            CharDev::Null => (1, 3),
            CharDev::Zero => (1, 5),
            CharDev::Raw(a, b) => (*a, *b),
        }
    }
}

/// What an inode is.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum InodeKind {
    File,
    Dir,
    Chr(CharDev),
    /// A block device node (major, minor).
    Blk(u32, u32),
    /// A FIFO (named pipe) node.
    Fifo,
    /// A socket node.
    Sock,
    /// A symbolic link; `data` holds the target.
    Link,
}

/// What a generated (/proc, /sys) inode is. Stored on `Inode::gen`; the VFS
/// read / readdir / readlink paths call into `fs::procfs` to produce bytes.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ProcGen {
    /// The /proc root: children are one dir per live pid plus `self`.
    Root,
    /// /proc/self: a task directory for the reading task.
    SelfDir,
    /// /proc/<pid>: a task directory.
    PidDir(u32),
    /// A task file (comm, cmdline, stat, status); the u32 is the task pid
    /// (0 = the reading task).
    Comm(u32),
    Cmdline(u32),
    Stat(u32),
    Status(u32),
    /// A task readlink (exe, cwd, fd/1); the u32 is the task pid (0 = reader).
    Exe(u32),
    Cwd(u32),
    Fd1(u32),
}

/// One inode: its type, mode, owners, contents and (for directories) children.
pub struct Inode {
    /// Unique file serial number, reported as st_ino. Userspace tools (tar,
    /// cp, find) compare (st_dev, st_ino) pairs, so every inode needs its own.
    pub ino: u64,
    pub kind: InodeKind,
    /// Full mode, including the file-type bits.
    pub mode: u32,
    pub uid: u32,
    pub gid: u32,
    /// Regular-file contents.
    pub data: Vec<u8>,
    /// Directory entries, keyed by name.
    pub children: BTreeMap<String, InodeRef>,
    /// Access and modification times as (secs, nsecs) since the epoch.
    pub atime: (i64, i64),
    pub mtime: (i64, i64),
    /// Extended attributes: (name, value) pairs in insertion order, the way
    /// simple_xattr lists them on tmpfs.
    pub xattrs: Vec<(Vec<u8>, Vec<u8>)>,
    /// Hard-link count (files only; directory nlink is computed as 2+subdirs).
    pub nlink: usize,
    /// Truncate-to size override; None means the size is `data.len()`.
    pub size: Option<usize>,
    /// For generated pseudo-filesystem inodes (/proc, /sys): what to produce.
    pub gen: Option<ProcGen>,
    /// true when this inode belongs to a mounted ext2 filesystem.
    pub ext2: bool,
    /// ext2 inode number (0 = not yet assigned; assigned at sync time).
    pub ext2_ino: u32,
    /// Free bytes left in the last dirent of an ext2 directory.
    pub ext2_pad: usize,
}

pub type InodeRef = Rc<RefCell<Inode>>;

/// One mounted filesystem: `mntpoint` (absolute path in the root tree) is
/// served by `root` from now on. `fstype` is the Linux source/fstype string.
pub struct Mount {
    pub mntpoint: String,
    pub fstype: String,
    pub root: InodeRef,
}

/// The mount table (single CPU, so a plain static vec is enough).
static mut MOUNTS: Vec<Mount> = Vec::new();

/// Record a mount at `mntpoint` serving `root`.
pub fn add_mount(mntpoint: &str, fstype: &str, root: InodeRef) {
    // SAFETY: single CPU, no preemption.
    unsafe {
        MOUNTS.retain(|m| m.mntpoint != mntpoint);
        MOUNTS.push(Mount { mntpoint: mntpoint.to_string(), fstype: fstype.to_string(), root });
    }
}

/// Remove the mount at `mntpoint`, if any. Returns true when one was there.
pub fn remove_mount(mntpoint: &str) -> bool {
    // SAFETY: single CPU.
    unsafe {
        let n = MOUNTS.len();
        MOUNTS.retain(|m| m.mntpoint != mntpoint);
        MOUNTS.len() != n
    }
}

#[inline]
fn align4(n: usize) -> usize {
    (n + 3) & !3
}

/// ext4 directory-size bookkeeping: an entry whose name is `name_len` bytes
/// long was added to `parent`. ext4 first consumes the padding left in the
/// last dirent, then grows the used size.
pub fn ext2_dir_add(parent: &InodeRef, name_len: usize) {
    let rec = align4(8 + name_len);
    let bs = crate::fs::ext2::block_size();
    let mut p = parent.borrow_mut();
    if !p.ext2 || bs == 0 {
        return;
    }
    let cur = p.size.unwrap_or(bs);
    if p.ext2_pad >= rec {
        p.ext2_pad -= rec;
    } else {
        p.size = Some(cur + bs);
        p.ext2_pad = bs - rec;
    }
}

/// ext4 directory-size bookkeeping: an entry whose name is `name_len` bytes
/// long was removed from `parent`. ext4 does not re-pad the hole.
pub fn ext2_dir_rem(_parent: &InodeRef, _name_len: usize) {
    // ext4 leaves the hole: the directory size does not shrink.
}

/// The root inode mounted exactly at `path`, if any.
pub fn find_mount(path: &str) -> Option<InodeRef> {
    // SAFETY: single CPU.
    unsafe { MOUNTS.iter().find(|m| m.mntpoint == path).map(|m| m.root.clone()) }
}

/// st_ino allocator: Linux never reuses an inode number while it is alive.
static NEXT_INO: core::sync::atomic::AtomicU64 = core::sync::atomic::AtomicU64::new(1);

pub fn inode(kind: InodeKind, mode: u32) -> InodeRef {
    Rc::new(RefCell::new(Inode {
        ino: NEXT_INO.fetch_add(1, core::sync::atomic::Ordering::Relaxed),
        kind,
        mode,
        uid: 0,
        gid: 0,
        data: Vec::new(),
        children: BTreeMap::new(),
        atime: (0, 0),
        mtime: (0, 0),
        xattrs: Vec::new(),
        nlink: 1,
        size: None,
        gen: None,
        ext2: false,
        ext2_ino: 0,
        ext2_pad: 0,
    }))
}

/// The three device files pid 1 gets, plus the standard fd 0-2 inodes.
pub fn console_inode() -> InodeRef {
    let i = inode(InodeKind::Chr(CharDev::Console), S_IFCHR | 0o600);
    i
}
pub fn null_inode() -> InodeRef {
    inode(InodeKind::Chr(CharDev::Null), S_IFCHR | 0o666)
}
pub fn zero_inode() -> InodeRef {
    inode(InodeKind::Chr(CharDev::Zero), S_IFCHR | 0o666)
}

/// Build the VFS tree from an unpacked initramfs node. Symlinks become `Link`
/// inodes holding their target (followed by `walk`); device nodes become
/// character devices.
pub fn from_node(node: &Node) -> InodeRef {
    let meta = node.meta();
    match node {
        Node::Dir { children, .. } => {
            let root = inode(InodeKind::Dir, meta.mode);
            {
                let mut r = root.borrow_mut();
                r.uid = meta.uid;
                r.gid = meta.gid;
                r.atime = (meta.mtime as i64, 0);
                r.mtime = (meta.mtime as i64, 0);
                for (name, child) in children {
                    r.children.insert(name.clone(), from_node(child));
                }
            }
            root
        }
        Node::File { data, .. } => {
            let i = inode(InodeKind::File, meta.mode);
            {
                let mut r = i.borrow_mut();
                r.uid = meta.uid;
                r.gid = meta.gid;
                r.data = data.clone();
                r.atime = (meta.mtime as i64, 0);
                r.mtime = (meta.mtime as i64, 0);
            }
            i
        }
        Node::Symlink { target, .. } => {
            let i = inode(InodeKind::Link, S_IFLNK | 0o777);
            {
                let mut r = i.borrow_mut();
                r.data = target.clone();
                r.atime = (meta.mtime as i64, 0);
                r.mtime = (meta.mtime as i64, 0);
            }
            i
        }
        Node::ChrDev { major, minor, .. } => {
            let dev = match (*major, *minor) {
                (1, 5) => CharDev::Zero,
                (1, 3) => CharDev::Null,
                (5, 1) => CharDev::Console,
                (a, b) => CharDev::Raw(a, b),
            };
            inode(InodeKind::Chr(dev), meta.mode)
        }
    }
}

/// Split a path into its components, ignoring empty and `.` pieces.
fn components(path: &str) -> Vec<&str> {
    path.split('/')
        .filter(|c| !c.is_empty() && *c != ".")
        .collect()
}

/// Resolve `path` to an inode, or `None` if it does not exist. Symlinks are
/// followed (up to 40 of them, then ELOOP-style `None`). With `nofollow`, the
/// final component is not followed (a symlink there resolves to the link).
pub fn resolve(root: &InodeRef, path: &str) -> Option<InodeRef> {
    resolve_impl(root, path, false).ok()
}

/// Like `resolve`, but propagates ENOTDIR/ELOOP instead of collapsing to None.
pub fn resolve_e(root: &InodeRef, path: &str) -> Result<InodeRef, isize> {
    resolve_impl(root, path, false)
}

fn resolve_impl(root: &InodeRef, path: &str, nofollow: bool) -> Result<InodeRef, isize> {
    walk(root, path, !nofollow)
}

/// Physical path walk, as Linux's `link_path_walk`: every component is looked
/// up in the directory reached so far, `..` goes back to the real parent (so
/// `link/..` is the parent of the link's target, not of the link), symlinks
/// in the middle of a path are always followed and the final one only with
/// `follow_last` (or when the path ends in '/'). Walking through a
/// non-directory is ENOTDIR, a missing entry ENOENT, more than 40 links ELOOP.
/// Relative paths start at `root` (callers pass absolute paths).
fn walk(root: &InodeRef, path: &str, follow_last: bool) -> Result<InodeRef, isize> {
    if path.is_empty() {
        return Err(ENOENT);
    }
    let trailing_slash = path.ends_with('/');
    // The ancestors of the current inode; `stack.last()` is where we are.
    let mut stack: Vec<InodeRef> = vec![root.clone()];
    // The absolute path `stack.last()` denotes, so mountpoints can be matched.
    let mut cur_path = String::new();
    // Components still to walk, in reverse (so pushing a link target is cheap).
    let mut todo: Vec<String> = path.split('/').filter(|c| !c.is_empty()).rev().map(|c| c.to_string()).collect();
    let mut links = 0;
    while let Some(comp) = todo.pop() {
        let mut cur = stack.last().unwrap().clone();
        // Mount switch: if the current path is a mountpoint, descend into the
        // mounted filesystem's root instead of the underlying directory.
        if let Some(mroot) = find_mount(&cur_path) {
            *stack.last_mut().unwrap() = mroot.clone();
            cur = mroot;
        }
        // Generated pseudo-directories keep their children in step with live tasks.
        if matches!(cur.borrow().gen, Some(ProcGen::Root) | Some(ProcGen::SelfDir) | Some(ProcGen::PidDir(_))) {
            super::procfs::sync_children(&cur);
        }
        if !matches!(cur.borrow().kind, InodeKind::Dir) {
            return Err(ENOTDIR);
        }
        match comp.as_str() {
            "." => continue,
            ".." => {
                if stack.len() > 1 {
                    stack.pop();
                    let mut p = cur_path.clone();
                    if let Some(k) = p.rfind('/') {
                        p.truncate(k);
                    } else {
                        p.clear();
                    }
                    cur_path = p;
                }
                continue;
            }
            _ => {}
        }
        let next = cur.borrow().children.get(&comp).cloned().ok_or(ENOENT)?;
        let last = todo.is_empty();
        let is_link = matches!(next.borrow().kind, InodeKind::Link);
        if is_link && (!last || follow_last || trailing_slash) {
            links += 1;
            if links > 40 {
                return Err(ELOOP);
            }
            let target = String::from_utf8_lossy(&next.borrow().data).into_owned();
            if target.is_empty() {
                return Err(ENOENT);
            }
            if target.starts_with('/') {
                stack.truncate(1);
                cur_path.clear();
            }
            for c in target.split('/').filter(|c| !c.is_empty()).rev() {
                todo.push(c.to_string());
            }
            continue;
        }
        cur_path.push('/');
        cur_path.push_str(&comp);
        stack.push(next);
    }
    // If the resolved path is itself a mountpoint, serve the mounted root.
    if let Some(m) = find_mount(&cur_path) {
        return Ok(m);
    }
    let end = stack.pop().unwrap();
    if trailing_slash && !matches!(end.borrow().kind, InodeKind::Dir) {
        return Err(ENOTDIR);
    }
    Ok(end)
}

/// Split `path` into its parent directory (fully resolved) and final name,
/// for calls that create or remove an entry (mkdir, symlink, unlink...).
/// The name may be "." or ".."; callers decide what that means. A path with
/// no final name (`/`) yields the root and an empty name.
pub fn lookup_parent(root: &InodeRef, path: &str) -> Result<(InodeRef, String), isize> {
    if path.is_empty() {
        return Err(ENOENT);
    }
    let trimmed = path.trim_end_matches('/');
    let (dir, name) = match trimmed.rfind('/') {
        Some(i) => (&trimmed[..i], &trimmed[i + 1..]),
        None => ("", trimmed),
    };
    let parent = if dir.is_empty() {
        if path.starts_with('/') { root.clone() } else { walk(root, ".", true)? }
    } else {
        walk(root, dir, true)?
    };
    if !matches!(parent.borrow().kind, InodeKind::Dir) {
        return Err(ENOTDIR);
    }
    Ok((parent, name.to_string()))
}

/// O_CREAT's create step for a path that did not resolve: make a regular
/// file at `path`, but if the final component is a dangling symlink create
/// its target instead (as Linux does), unless `excl` (then EEXIST).
pub fn create_follow(root: &InodeRef, path: &str, mode: u32, excl: bool) -> Result<InodeRef, isize> {
    let mut path = path.to_string();
    for _ in 0..=40 {
        let (parent, name) = lookup_parent(root, &path)?;
        if name.is_empty() || name == "." || name == ".." || path.ends_with('/') {
            return Err(EISDIR);
        }
        let existing = parent.borrow().children.get(&name).cloned();
        match existing {
            None => {
                let f = inode(InodeKind::File, S_IFREG | (mode & 0o7777));
                let nlen = name.len();
                parent.borrow_mut().children.insert(name, f.clone());
                ext2_dir_add(&parent, nlen);
                return Ok(f);
            }
            Some(c) if matches!(c.borrow().kind, InodeKind::Link) => {
                if excl {
                    return Err(EEXIST);
                }
                let target = String::from_utf8_lossy(&c.borrow().data).into_owned();
                path = if target.starts_with('/') {
                    target
                } else {
                    let dir = &path[..path.rfind('/').map(|i| i + 1).unwrap_or(0)];
                    let mut s = dir.to_string();
                    s.push_str(&target);
                    s
                };
            }
            Some(_) => return Err(EEXIST),
        }
    }
    Err(ELOOP)
}

/// The absolute path of `target` in the tree under `root` (directories only
/// are searched through), or `None` if it is not reachable. Used to turn a
/// directory fd into a path for the *at() calls.
pub fn path_of(root: &InodeRef, target: &InodeRef) -> Option<String> {
    if Rc::ptr_eq(root, target) {
        return Some("/".to_string());
    }
    fn rec(dir: &InodeRef, target: &InodeRef, prefix: &mut String) -> bool {
        for (name, child) in dir.borrow().children.iter() {
            let len = prefix.len();
            prefix.push('/');
            prefix.push_str(name);
            if Rc::ptr_eq(child, target) {
                return true;
            }
            if matches!(child.borrow().kind, InodeKind::Dir) && rec(child, target, prefix) {
                return true;
            }
            prefix.truncate(len);
        }
        false
    }
    let mut s = String::new();
    if rec(root, target, &mut s) { Some(s) } else { None }
}

/// Resolve like `resolve`, but fail with ELOOP if the final component is a
/// symlink and `nofollow` is set.
pub fn resolve_noFollow(root: &InodeRef, path: &str, nofollow: bool) -> Result<InodeRef, isize> {
    resolve_impl(root, path, nofollow)
}

/// The parent directory of `path`, or `None` if the path has no parent.
pub fn parent_of(root: &InodeRef, path: &str) -> Option<InodeRef> {
    let comps = components(path);
    if comps.is_empty() {
        return Some(root.clone());
    }
    let parent_path = {
        let mut s = String::new();
        for c in &comps[..comps.len() - 1] {
            s.push('/');
            s.push_str(c);
        }
        if s.is_empty() {
            "/".to_string()
        } else {
            s
        }
    };
    resolve(root, &parent_path)
}

/// `mkdir -p`: create every missing directory along `path`.
pub fn mkdir(root: &InodeRef, path: &str) -> Result<(), isize> {
    if path.is_empty() || path == "/" {
        return Ok(());
    }
    if resolve(root, path).is_some() {
        return Err(EEXIST);
    }
    // Walk component by component, creating as needed.
    let mut cur = root.clone();
    for comp in components(path) {
        let existing = cur.borrow().children.get(comp).cloned();
        let next = match existing {
            Some(c) => c,
            None => {
                let d = inode(InodeKind::Dir, S_IFDIR | 0o755);
                {
                    let mut dn = d.borrow_mut();
                    let par = cur.borrow();
                    dn.ext2 = par.ext2;
                    if par.ext2 {
                        let bs = crate::fs::ext2::block_size();
                        dn.size = Some(bs);
                        dn.ext2_pad = bs - 24;
                    }
                }
                cur.borrow_mut().children.insert(comp.to_string(), d.clone());
                ext2_dir_add(&cur, comp.len());
                d
            }
        };
        if !matches!(next.borrow().kind, InodeKind::Dir) {
            return Err(ENOTDIR);
        }
        cur = next;
    }
    Ok(())
}

/// Create a regular file at `path`. Fails if it exists or the parent is missing.
pub fn create(root: &InodeRef, path: &str, mode: u32) -> Result<InodeRef, isize> {
    let name = components(path).last().ok_or(ENOENT)?.to_string();
    let parent = parent_of(root, path).ok_or(ENOENT)?;
    if !matches!(parent.borrow().kind, InodeKind::Dir) {
        return Err(ENOTDIR);
    }
    if parent.borrow().children.contains_key(&name) {
        return Err(EEXIST);
    }
    let f = inode(InodeKind::File, S_IFREG | (mode & 0o7777));
    let nlen = name.len();
    parent.borrow_mut().children.insert(name, f.clone());
    ext2_dir_add(&parent, nlen);
    Ok(f)
}

/// Create a symbolic link at `path` pointing at `target`. Fails if the name
/// is taken or the parent is missing.
pub fn symlink(root: &InodeRef, path: &str, target: &str) -> Result<(), isize> {
    let name = components(path).last().ok_or(ENOENT)?.to_string();
    let parent = parent_of(root, path).ok_or(ENOENT)?;
    if !matches!(parent.borrow().kind, InodeKind::Dir) {
        return Err(ENOTDIR);
    }
    if parent.borrow().children.contains_key(&name) {
        return Err(EEXIST);
    }
    let l = inode(InodeKind::Link, S_IFLNK | 0o777);
    l.borrow_mut().data = target.as_bytes().to_vec();
    let nlen = name.len();
    parent.borrow_mut().children.insert(name, l);
    ext2_dir_add(&parent, nlen);
    Ok(())
}

/// Remove the directory entry `path`. Fails if it is missing or a directory.
pub fn unlink(root: &InodeRef, path: &str) -> Result<(), isize> {
    let name = components(path).last().ok_or(ENOENT)?.to_string();
    let parent = parent_of(root, path).ok_or(ENOENT)?;
    if !matches!(parent.borrow().kind, InodeKind::Dir) {
        return Err(ENOTDIR);
    }
    let child = parent.borrow().children.get(&name).cloned().ok_or(ENOENT)?;
    if matches!(child.borrow().kind, InodeKind::Dir) {
        return Err(EISDIR);
    }
    parent.borrow_mut().children.remove(&name);
    ext2_dir_rem(&parent, name.len());
    let mut c = child.borrow_mut();
    if c.nlink > 1 {
        c.nlink -= 1;
    }
    Ok(())
}

/// Hard-link `oldpath` onto `newpath`. With `follow`, a final symlink in
/// `oldpath` is followed (linkat's AT_SYMLINK_FOLLOW); otherwise the link is
/// made to the symlink inode itself, as plain link() does. Fails EEXIST if
/// `newpath` exists, ENOENT/ENOTDIR if the parents are missing.
pub fn link_at(root: &InodeRef, oldpath: &str, newpath: &str, follow: bool) -> Result<(), isize> {
    let old_name = components(oldpath).last().ok_or(ENOENT)?.to_string();
    let old_parent = parent_of(root, oldpath).ok_or(ENOENT)?;
    if !matches!(old_parent.borrow().kind, InodeKind::Dir) {
        return Err(ENOTDIR);
    }
    let target = old_parent
        .borrow()
        .children
        .get(&old_name)
        .cloned()
        .ok_or(ENOENT)?;
    let new_name = components(newpath).last().ok_or(ENOENT)?.to_string();
    let new_parent = parent_of(root, newpath).ok_or(ENOENT)?;
    if !matches!(new_parent.borrow().kind, InodeKind::Dir) {
        return Err(ENOTDIR);
    }
    if new_parent.borrow().children.contains_key(&new_name) {
        return Err(EEXIST);
    }
    let inode = if follow {
        // Resolve oldpath following the final symlink (linkat AT_SYMLINK_FOLLOW):
        // resolve_noFollow's third arg is nofollow, so pass false to follow.
        resolve_noFollow(root, oldpath, false)?
    } else {
        target
    };
    let nlen = new_name.len();
    new_parent.borrow_mut().children.insert(new_name, inode.clone());
    ext2_dir_add(&new_parent, nlen);
    let mut c = inode.borrow_mut();
    c.nlink += 1;
    Ok(())
}

/// Rename `oldpath` onto `newpath`, replacing `newpath` if it exists. The
/// entry is moved, not copied, so a symlink is renamed as a symlink. A file
/// onto a directory is EISDIR; a directory onto a non-directory is ENOTDIR;
/// a missing newpath parent is ENOENT. Renaming onto itself is a no-op 0.
pub fn rename(root: &InodeRef, oldpath: &str, newpath: &str) -> Result<(), isize> {
    let old_name = components(oldpath).last().ok_or(ENOENT)?.to_string();
    let old_parent = parent_of(root, oldpath).ok_or(ENOENT)?;
    if !matches!(old_parent.borrow().kind, InodeKind::Dir) {
        return Err(ENOTDIR);
    }
    let child = old_parent
        .borrow()
        .children
        .get(&old_name)
        .cloned()
        .ok_or(ENOENT)?;
    let new_name = components(newpath).last().ok_or(ENOENT)?.to_string();
    let new_parent = parent_of(root, newpath).ok_or(ENOENT)?;
    if !matches!(new_parent.borrow().kind, InodeKind::Dir) {
        return Err(ENOTDIR);
    }
    let existing = new_parent.borrow().children.get(&new_name).cloned();
    if let Some(existing) = existing {
        let ex_dir = matches!(existing.borrow().kind, InodeKind::Dir);
        let ch_dir = matches!(child.borrow().kind, InodeKind::Dir);
        if ex_dir && !ch_dir {
            return Err(EISDIR);
        }
        if !ex_dir && ch_dir {
            return Err(ENOTDIR);
        }
        new_parent.borrow_mut().children.remove(&new_name);
        ext2_dir_rem(&new_parent, new_name.len());
    }
    let onlen = old_name.len();
    let nnlen = new_name.len();
    old_parent.borrow_mut().children.remove(&old_name);
    ext2_dir_rem(&old_parent, onlen);
    new_parent.borrow_mut().children.insert(new_name, child);
    ext2_dir_add(&new_parent, nnlen);
    Ok(())
}

/// renameat2 flags (linux/fs.h).
pub const RENAME_NOREPLACE: u64 = 1;
pub const RENAME_EXCHANGE: u64 = 2;
pub const RENAME_WHITEOUT: u64 = 4;

/// renameat2(2): `rename` plus flags. NOREPLACE fails with EEXIST if the
/// target exists; EXCHANGE swaps the two entries; WHITEOUT leaves a char
/// device (0:0) at the target and removes the source. Unknown flags are
/// EINVAL.
pub fn rename2(
    root: &InodeRef,
    oldpath: &str,
    newpath: &str,
    flags: u64,
) -> Result<(), isize> {
    if flags & !(RENAME_NOREPLACE | RENAME_EXCHANGE | RENAME_WHITEOUT) != 0 {
        return Err(EINVAL);
    }
    let old_name = components(oldpath).last().ok_or(ENOENT)?.to_string();
    let old_parent = parent_of(root, oldpath).ok_or(ENOENT)?;
    if !matches!(old_parent.borrow().kind, InodeKind::Dir) {
        return Err(ENOTDIR);
    }
    let child = old_parent
        .borrow()
        .children
        .get(&old_name)
        .cloned()
        .ok_or(ENOENT)?;
    let new_name = components(newpath).last().ok_or(ENOENT)?.to_string();
    let new_parent = parent_of(root, newpath).ok_or(ENOENT)?;
    if !matches!(new_parent.borrow().kind, InodeKind::Dir) {
        return Err(ENOTDIR);
    }
    let existing = new_parent.borrow().children.get(&new_name).cloned();

    if flags & RENAME_NOREPLACE != 0 && existing.is_some() {
        return Err(EEXIST);
    }
    if flags & RENAME_EXCHANGE != 0 {
        let ex = existing.ok_or(ENOENT)?;
        // Swap the two entries, handling the same-directory case (where a
        // naive insert would overwrite one side with itself).
        let tmp = child.clone();
        old_parent.borrow_mut().children.insert(old_name, ex);
        new_parent.borrow_mut().children.insert(new_name, tmp);
        return Ok(());
    }
    if flags & RENAME_WHITEOUT != 0 {
        // Move the source onto the target, then leave a whiteout (char 0:0)
        // at the source — the overlayfs rename-whiteout behaviour.
        let wo = inode(InodeKind::Chr(CharDev::Raw(0, 0)), S_IFCHR);
        new_parent.borrow_mut().children.insert(new_name, child);
        old_parent.borrow_mut().children.insert(old_name, wo);
        return Ok(());
    }
    rename(root, oldpath, newpath)
}
/// Where a `seek` starts from.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SeekFrom {
    Start(usize),
    End(isize),
    Cur(isize),
}

/// Reading half of the `File` trait.
pub trait ReadFile {
    fn read(&mut self, buf: &mut [u8]) -> Result<usize, isize>;
}
/// Writing half of the `File` trait.
pub trait WriteFile {
    fn write(&mut self, buf: &[u8]) -> Result<usize, isize>;
}
/// Seeking half of the `File` trait.
pub trait SeekFile {
    fn seek(&mut self, pos: SeekFrom) -> Result<usize, isize>;
}

/// An open file description: an inode plus the offset and flags the process
/// opened it with. Several fds can share one description (dup), and each has
/// its own offset.
#[derive(Clone)]
pub struct OpenFile {
    pub inode: InodeRef,
    pub offset: usize,
    pub flags: u32,
    /// Byte position into the directory listing for getdents64.
    pub dir_off: usize,
    /// Set for the two ends of a pipe.
    pub pipe: Option<Rc<RefCell<Pipe>>>,
    /// This fd's share of its pipe end: the pipe counts readers and writers
    /// by how many of these are alive, so dup, fork, close and exit keep the
    /// counts right without bookkeeping.
    pipe_end: Option<Rc<()>>,
    /// Set for event-source fds (eventfd, signalfd, timerfd, inotify,
    /// fanotify).
    pub ev: Option<Rc<RefCell<EventSrc>>>,
    /// Set for epoll fds: the list of watched fds and their events.
    pub ep: Option<Rc<RefCell<Epoll>>>,
    /// Set for socket fds (AF_UNIX).
    pub sock: Option<super::socket::SockRef>,
    /// This description's flock state: 0 = unlocked, else the lock type
    /// (LOCK_SH 1 or LOCK_EX 2). flock is per open file description.
    pub flock: u32,
}

/// One watched fd of an epoll instance.
pub struct EpollItem {
    pub fd: i32,
    pub events: u32,
    pub data: u64,
}

/// An epoll instance: the fds registered with epoll_ctl(2).
pub struct Epoll {
    pub items: alloc::vec::Vec<EpollItem>,
}

/// The kinds of event-source fd.
#[derive(Clone, Copy, PartialEq)]
pub enum EvKind {
    Eventfd,
    Signal,
    Timer,
    Inotify,
    Fanotify,
    Mq,
    Pidfd,
}

/// Shared state of an event-source fd: the eventfd counter (and its
/// semaphore mode), the signalfd mask and the inotify watch-descriptor
/// counter.
pub struct EventSrc {
    pub kind: EvKind,
    pub counter: u64,
    pub sem: bool,
    pub mask: u64,
    /// Next inotify watch descriptor; Linux numbers them from 1.
    pub next_wd: i32,
    /// Active inotify watch descriptors on this instance.
    pub wds: alloc::vec::Vec<i32>,
    /// POSIX message-queue messages: (priority, text) in arrival order.
    pub msgs: alloc::vec::Vec<(u32, alloc::vec::Vec<u8>)>,
}

/// Linux's default pipe capacity.
pub const PIPE_CAPACITY: usize = 65536;

/// A pipe: the byte buffer plus weak handles counting each end's fds.
pub struct Pipe {
    pub buf: Vec<u8>,
    read_end: alloc::rc::Weak<()>,
    write_end: alloc::rc::Weak<()>,
}

impl Pipe {
    /// A fresh pipe and its two ends (read, write), each with one fd's share.
    pub fn new_pair(flags: u32) -> (OpenFile, OpenFile) {
        let r = Rc::new(());
        let w = Rc::new(());
        let pipe = Rc::new(RefCell::new(Pipe { buf: Vec::new(), read_end: Rc::downgrade(&r), write_end: Rc::downgrade(&w) }));
        let rf = OpenFile { inode: null_inode(), offset: 0, flags: O_RDONLY | (flags & (O_NONBLOCK | O_CLOEXEC)), dir_off: 0, pipe: Some(pipe.clone()), pipe_end: Some(r), ev: None, ep: None, sock: None, flock: 0 };
        let wf = OpenFile { inode: null_inode(), offset: 0, flags: O_WRONLY | (flags & (O_NONBLOCK | O_CLOEXEC)), dir_off: 0, pipe: Some(pipe), pipe_end: Some(w), ev: None, ep: None, sock: None, flock: 0 };
        (rf, wf)
    }
    /// Fds open on the read end.
    pub fn readers(&self) -> usize {
        self.read_end.strong_count()
    }
    /// Fds open on the write end.
    pub fn writers(&self) -> usize {
        self.write_end.strong_count()
    }
}

impl OpenFile {
    /// A copy sharing this description's inode and pipe (a dup).
    pub fn clone_of(&self) -> OpenFile {
        // A duplicated description counts as another reference to the socket.
        if let Some(s) = &self.sock {
            s.borrow_mut().refs += 1;
        }
        OpenFile {
            inode: self.inode.clone(),
            offset: self.offset,
            flags: self.flags,
            dir_off: self.dir_off,
            pipe: self.pipe.clone(),
            pipe_end: self.pipe_end.clone(),
            ev: self.ev.clone(),
            ep: self.ep.clone(),
            sock: self.sock.clone(),
            flock: self.flock,
        }
    }

    pub fn new(inode: InodeRef, flags: u32) -> Self {
        OpenFile { inode, offset: 0, flags, dir_off: 0, pipe: None, pipe_end: None, ev: None, ep: None, sock: None, flock: 0 }
    }

    /// An event-source fd (eventfd and friends), readable and writable.
    pub fn new_event(kind: EvKind, flags: u32, counter: u64, sem: bool, mask: u64) -> Self {
        OpenFile {
            inode: null_inode(),
            offset: 0,
            flags: O_RDWR | (flags & (O_NONBLOCK | O_CLOEXEC)),
            dir_off: 0,
            pipe: None,
            pipe_end: None,
            ev: Some(Rc::new(RefCell::new(EventSrc { kind, counter, sem, mask, next_wd: 1, wds: alloc::vec::Vec::new(), msgs: alloc::vec::Vec::new() }))),
            ep: None,
            sock: None,
            flock: 0,
        }
    }

    /// An event-source fd sharing an existing EventSrc (POSIX message queues).
    pub fn new_event_src(kind: EvKind, flags: u32, src: Rc<RefCell<EventSrc>>) -> Self {
        OpenFile {
            inode: null_inode(),
            offset: 0,
            flags: O_RDWR | (flags & (O_NONBLOCK | O_CLOEXEC)),
            dir_off: 0,
            pipe: None,
            pipe_end: None,
            ev: Some(src),
            ep: None,
            sock: None,
            flock: 0,
        }
    }

    /// An epoll instance fd (epoll_create1), holding its watch list.
    pub fn new_epoll(flags: u32) -> Self {
        OpenFile {
            inode: null_inode(),
            offset: 0,
            flags: O_RDWR | (flags & (O_NONBLOCK | O_CLOEXEC)),
            dir_off: 0,
            pipe: None,
            pipe_end: None,
            ev: None,
            ep: Some(Rc::new(RefCell::new(Epoll { items: alloc::vec::Vec::new() }))),
            sock: None,
            flock: 0,
        }
    }

    /// A socket fd: the shared socket plus open flags.
    pub fn sock_of(sock: super::socket::SockRef, flags: u32) -> Self {
        OpenFile { inode: null_inode(), offset: 0, flags, dir_off: 0, pipe: None, pipe_end: None, ev: None, ep: None, sock: Some(sock), flock: 0 }
    }

    pub fn writable(&self) -> bool {
        self.flags & 3 != O_RDONLY
    }
    pub fn readable(&self) -> bool {
        self.flags & 3 != O_WRONLY
    }

    fn device_read(&mut self, buf: &mut [u8]) -> Result<usize, isize> {
        match self.inode.borrow().kind {
            InodeKind::Chr(CharDev::Zero) => {
                for b in buf.iter_mut() {
                    *b = 0;
                }
                Ok(buf.len())
            }
            InodeKind::Chr(CharDev::Null) => Ok(0),
            InodeKind::Chr(CharDev::Console) => Ok(0), // no input yet
            InodeKind::Chr(CharDev::Raw(..)) => Err(ENXIO),
            InodeKind::Fifo | InodeKind::Blk(..) | InodeKind::Sock => Ok(0),
            _ => Err(ENOTDIR),
        }
    }

    fn device_write(&mut self, buf: &[u8]) -> Result<usize, isize> {
        match self.inode.borrow().kind {
            InodeKind::Chr(CharDev::Console) => {
                crate::serial::write_bytes(buf);
                Ok(buf.len())
            }
            InodeKind::Chr(CharDev::Null) | InodeKind::Chr(CharDev::Zero) => Ok(buf.len()),
            InodeKind::Chr(CharDev::Raw(..)) => Err(ENXIO),
            InodeKind::Fifo | InodeKind::Blk(..) | InodeKind::Sock => Ok(buf.len()),
            _ => Err(ENOTDIR),
        }
    }
}

impl ReadFile for OpenFile {
    fn read(&mut self, buf: &mut [u8]) -> Result<usize, isize> {
        if !self.readable() {
            return Err(EBADF);
        }
        if let Some(s) = self.sock.clone() {
            if buf.is_empty() {
                return Ok(0);
            }
            loop {
                {
                    let mut sk = s.borrow_mut();
                    if !sk.rx.is_empty() || sk.shutdown & 1 != 0 || sk.peer_closed {
                        if sk.rx.is_empty() && sk.peer_closed {
                            return Ok(0); // drained and the peer is gone: EOF
                        }
                        return sk.recv_from_self(buf);
                    }
                    if self.flags & O_NONBLOCK != 0 {
                        return Err(EAGAIN);
                    }
                }
                crate::task::yield_now();
            }
        }
        if let Some(ev) = self.ev.clone() {
            // Event sources read as an 8-byte little-endian value; the
            // counter resets (or steps down by one in semaphore mode).
            if buf.len() < 8 {
                return Err(EINVAL);
            }
            loop {
                let mut e = ev.borrow_mut();
                if e.counter > 0 {
                    let v = if e.sem { 1 } else { e.counter };
                    e.counter = if e.sem { e.counter - 1 } else { 0 };
                    buf[..8].copy_from_slice(&v.to_le_bytes());
                    return Ok(8);
                }
                if self.flags & O_NONBLOCK != 0 {
                    return Err(EAGAIN);
                }
                drop(e);
                crate::task::yield_now();
            }
        }
        if let Some(p) = self.pipe.clone() {
            if buf.is_empty() {
                return Ok(0);
            }
            loop {
                // try_borrow: the pipe RefCell is shared and the timer can
                // preempt, so never borrow_mut blindly; if another context
                // holds it, yield and retry.
                let mut pr = match p.try_borrow_mut() {
                    Ok(pr) => pr,
                    Err(_) => {
                        crate::task::yield_now();
                        continue;
                    }
                };
                if !pr.buf.is_empty() {
                    let n = core::cmp::min(buf.len(), pr.buf.len());
                    buf[..n].copy_from_slice(&pr.buf[..n]);
                    pr.buf.drain(..n);
                    return Ok(n);
                }
                if pr.writers() == 0 {
                    return Ok(0); // every write end closed: EOF
                }
                if self.flags & O_NONBLOCK != 0 {
                    return Err(EAGAIN);
                }
                drop(pr);
                // A ready signal ends the wait (EINTR; SA_RESTART is handled
                // by the read syscall).
                if crate::signal::deliver::sig_ready() {
                    return Err(EINTR);
                }
                // Empty with writers left: let them run.
                crate::task::yield_now();
            }
        }
        let inode = self.inode.clone();
        let kind = inode.borrow().kind;
        if matches!(kind, InodeKind::Dir) {
            return Err(EISDIR);
        }
        match kind {
            InodeKind::Chr(_) => self.device_read(buf),
            _ => {
                // Generated pseudo-files (/proc) produce their bytes on read.
                if let Some(g) = inode.borrow().gen {
                    let data = super::procfs::read_file(g, self.offset);
                    if self.offset >= data.len() {
                        return Ok(0);
                    }
                    let n = core::cmp::min(buf.len(), data.len() - self.offset);
                    buf[..n].copy_from_slice(&data[self.offset..self.offset + n]);
                    self.offset += n;
                    return Ok(n);
                }
                let data = &inode.borrow().data;
                if self.offset >= data.len() {
                    return Ok(0);
                }
                let n = core::cmp::min(buf.len(), data.len() - self.offset);
                buf[..n].copy_from_slice(&data[self.offset..self.offset + n]);
                self.offset += n;
                Ok(n)
            }
        }
    }
}

impl WriteFile for OpenFile {
    fn write(&mut self, buf: &[u8]) -> Result<usize, isize> {
        if !self.writable() {
            return Err(EBADF);
        }
        if let Some(s) = self.sock.clone() {
            let mut done = 0;
            loop {
                {
                    let mut sk = s.borrow_mut();
                    let n = sk.send_to_peer(&buf[done..])?;
                    done += n;
                    if done == buf.len() {
                        return Ok(done);
                    }
                    if self.flags & O_NONBLOCK != 0 {
                        return if done > 0 { Ok(done) } else { Err(EAGAIN) };
                    }
                }
                crate::task::yield_now();
            }
        }
        if let Some(ev) = self.ev.clone() {
            // Only eventfd takes writes: exactly 8 bytes added to the counter.
            if ev.borrow().kind != EvKind::Eventfd {
                return Err(EINVAL);
            }
            if buf.len() != 8 {
                return Err(EINVAL);
            }
            let mut val = [0u8; 8];
            val.copy_from_slice(&buf[..8]);
            let val = u64::from_le_bytes(val);
            let mut e = ev.borrow_mut();
            e.counter = e.counter.saturating_add(val).min(u64::MAX - 1);
            return Ok(8);
        }
        if let Some(p) = self.pipe.clone() {
            let mut done = 0;
            loop {
                let mut pr = match p.try_borrow_mut() {
                    Ok(pr) => pr,
                    Err(_) => {
                        crate::task::yield_now();
                        continue;
                    }
                };
                if pr.readers() == 0 {
                    // SIGPIPE to the writer (default: terminate); the
                    // delivery happens on the way back to user mode.
                    crate::signal::deliver::send(crate::task::current_pid(), 13, crate::signal::deliver::SI_KERNEL, None).ok();
                    return if done > 0 { Ok(done) } else { Err(EPIPE) };
                }
                let room = PIPE_CAPACITY.saturating_sub(pr.buf.len());
                let n = room.min(buf.len() - done);
                pr.buf.extend_from_slice(&buf[done..done + n]);
                done += n;
                if done == buf.len() {
                    return Ok(done);
                }
                if self.flags & O_NONBLOCK != 0 {
                    return if done > 0 { Ok(done) } else { Err(EAGAIN) };
                }
                drop(pr);
                // A ready signal ends the wait (EINTR; SA_RESTART is handled
                // by the write syscall).
                if crate::signal::deliver::sig_ready() {
                    return Err(EINTR);
                }
                // Full with readers left: let them drain it.
                crate::task::yield_now();
            }
        }
        let kind = self.inode.borrow().kind;
        match kind {
            InodeKind::Chr(_) => self.device_write(buf),
            _ => {
                if self.flags & O_APPEND != 0 {
                    self.offset = self.inode.borrow().data.len();
                }
                let newlen = {
                    let data = &mut self.inode.borrow_mut().data;
                    if self.offset + buf.len() > data.len() {
                        data.resize(self.offset + buf.len(), 0);
                    }
                    data[self.offset..self.offset + buf.len()].copy_from_slice(buf);
                    self.offset += buf.len();
                    data.len()
                };
                // Linux i_size tracks the written extent end.
                self.inode.borrow_mut().size = Some(newlen);
                Ok(buf.len())
            }
        }
    }
}

impl SeekFile for OpenFile {
    fn seek(&mut self, pos: SeekFrom) -> Result<usize, isize> {
        if self.pipe.is_some() || self.ev.is_some() || self.sock.is_some() || self.ep.is_some() {
            return Err(ESPIPE);
        }
        let len = self.inode.borrow().data.len();
        let new = match pos {
            SeekFrom::Start(n) => n as isize,
            SeekFrom::End(off) => len as isize + off,
            SeekFrom::Cur(off) => self.offset as isize + off,
        };
        if new < 0 {
            return Err(EINVAL);
        }
        self.offset = new as usize;
        Ok(self.offset)
    }
}

/// A process's file-descriptor table. `insert` hands out the lowest free fd;
/// `O_CLOEXEC` descriptions are reported by `cloexec_fds` so `execve` can close
/// them.
pub struct FdTable {
    entries: BTreeMap<u32, OpenFile>,
}

impl FdTable {
    pub fn new() -> Self {
        FdTable { entries: BTreeMap::new() }
    }

    /// The lowest fd not currently in use.
    pub fn lowest_free(&self) -> u32 {
        let mut fd = 0;
        while self.entries.contains_key(&fd) {
            fd += 1;
        }
        fd
    }

    /// The lowest fd at or above `min` not currently in use (F_DUPFD).
    pub fn lowest_free_from(&self, min: u32) -> u32 {
        let mut fd = min;
        while self.entries.contains_key(&fd) {
            fd += 1;
        }
        fd
    }

    /// Install `of` and return the fd it got (the lowest free one).
    pub fn insert(&mut self, of: OpenFile) -> u32 {
        let fd = self.lowest_free();
        self.entries.insert(fd, of);
        fd
    }

    /// Install `of` at exactly `fd` (dup2/dup3).
    pub fn insert_at(&mut self, fd: u32, of: OpenFile) {
        self.entries.insert(fd, of);
    }

    pub fn get(&self, fd: u32) -> Option<&OpenFile> {
        self.entries.get(&fd)
    }
    pub fn get_mut(&mut self, fd: u32) -> Option<&mut OpenFile> {
        self.entries.get_mut(&fd)
    }
    pub fn close(&mut self, fd: u32) -> Option<OpenFile> {
        self.entries.remove(&fd)
    }

    /// Close every fd in `[first, last]` (close_range(2)). Returns the count.
    pub fn close_range(&mut self, first: u32, last: u32) -> usize {
        let mut n = 0;
        let fds: Vec<u32> = self.entries.range(first..=last).map(|(fd, _)| *fd).collect();
        for fd in fds {
            self.entries.remove(&fd);
            n += 1;
        }
        n
    }

    /// Every fd whose description has O_CLOEXEC set, lowest first.
    pub fn cloexec_fds(&self) -> Vec<u32> {
        self.entries
            .iter()
            .filter(|(_, of)| of.flags & O_CLOEXEC != 0)
            .map(|(fd, _)| *fd)
            .collect()
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// The table a fork child gets: every fd duplicated.
    pub fn fork_clone(&self) -> FdTable {
        FdTable { entries: self.entries.iter().map(|(fd, of)| (*fd, of.clone_of())).collect() }
    }
}

/// Open `path` for `flags`, creating it if O_CREAT is set. Returns the fd.
pub fn open(root: &InodeRef, fds: &mut FdTable, path: &str, flags: u32, mode: u32) -> Result<u32, isize> {
    let mut inode = match resolve(root, path) {
        Some(i) => i,
        None => {
            if flags & O_CREAT == 0 {
                return Err(ENOENT);
            }
            if flags & O_EXCL != 0 && resolve(root, path).is_some() {
                return Err(EEXIST);
            }
            create(root, path, mode)?
        }
    };
    if flags & O_TRUNC != 0 {
        if matches!(inode.borrow().kind, InodeKind::File) {
            inode.borrow_mut().data.clear();
        }
    }
    if flags & O_DIRECTORY != 0 && !matches!(inode.borrow().kind, InodeKind::Dir) {
        return Err(ENOTDIR);
    }
    let fd = fds.insert(OpenFile::new(inode, flags & !(O_CREAT | O_EXCL)));
    Ok(fd)
}

/// The boot-time proof that the VFS works: create/write/read/seek/unlink/mkdir
/// over a tmpfs root, the fd table's lowest-free and O_CLOEXEC behaviour, and
/// the device files. Returns the number of sub-tests that passed (of 8).
pub fn selftest() -> usize {
    let mut passed = 0;
    let root = inode(InodeKind::Dir, S_IFDIR | 0o755);

    // 1. create + write + read back.
    let f = create(&root, "/a.txt", 0o644).unwrap();
    {
        let mut of = OpenFile::new(f.clone(), O_RDWR);
        assert_eq!(of.write(b"hello vfs").unwrap(), 9);
        of.seek(SeekFrom::Start(0)).unwrap();
        let mut buf = [0u8; 16];
        assert_eq!(of.read(&mut buf).unwrap(), 9);
        assert_eq!(&buf[..9], b"hello vfs");
    }
    passed += 1;

    // 2. the file really is in the tree with its contents.
    assert_eq!(resolve(&root, "/a.txt").unwrap().borrow().data, b"hello vfs");
    passed += 1;

    // 3. mkdir + nested create.
    mkdir(&root, "/d/e").unwrap();
    create(&root, "/d/e/f", 0o600).unwrap();
    assert!(resolve(&root, "/d/e/f").is_some());
    passed += 1;

    // 4. unlink removes it; a second unlink is ENOENT.
    unlink(&root, "/a.txt").unwrap();
    assert!(resolve(&root, "/a.txt").is_none());
    assert_eq!(unlink(&root, "/a.txt"), Err(ENOENT));
    passed += 1;

    // 5. fd table hands out the lowest free fd.
    let mut fds = FdTable::new();
    let c = console_inode();
    let n = null_inode();
    let z = zero_inode();
    assert_eq!(fds.insert(OpenFile::new(c.clone(), O_RDWR)), 0);
    assert_eq!(fds.insert(OpenFile::new(n, O_WRONLY)), 1);
    assert_eq!(fds.insert(OpenFile::new(z, O_RDONLY)), 2);
    assert_eq!(fds.insert(OpenFile::new(c.clone(), O_RDONLY)), 3);
    assert!(fds.close(1).is_some());
    assert_eq!(fds.lowest_free(), 1); // fd 1 was just freed
    passed += 1;

    // 6. O_CLOEXEC is reported for exactly the fds that set it.
    let mut fds2 = FdTable::new();
    fds2.insert(OpenFile::new(c.clone(), O_RDONLY | O_CLOEXEC));
    fds2.insert(OpenFile::new(c.clone(), O_RDONLY));
    fds2.insert(OpenFile::new(c, O_RDWR | O_CLOEXEC));
    assert_eq!(fds2.cloexec_fds(), vec![0, 2]);
    passed += 1;

    // 7. /dev/null discards, /dev/zero reads zeros.
    let mut nul = OpenFile::new(null_inode(), O_WRONLY);
    assert_eq!(nul.write(b"ignored").unwrap(), 7);
    let mut zer = OpenFile::new(zero_inode(), O_RDONLY);
    let mut zb = [0xffu8; 4];
    assert_eq!(zer.read(&mut zb).unwrap(), 4);
    assert_eq!(zb, [0, 0, 0, 0]);
    passed += 1;

    // 8. open() through the fd table creates and truncates.
    let mut fds3 = FdTable::new();
    let fd = open(&root, &mut fds3, "/b.txt", O_CREAT | O_RDWR | O_TRUNC, 0o644).unwrap();
    assert_eq!(fd, 0);
    let of = fds3.get_mut(0).unwrap();
    assert_eq!(of.write(b"xyz").unwrap(), 3);
    assert_eq!(resolve(&root, "/b.txt").unwrap().borrow().data, b"xyz");
    passed += 1;

    passed
}
