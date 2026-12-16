//! A process's files: its VFS root (the unpacked initramfs), its fd table
//! (fds 0-2 on /dev/console for /init) and its cwd. Each task owns one; the
//! scheduler points the global at the running task's, and syscalls in
//! `syscall::sys` reach it through `with`.

use alloc::string::{String, ToString};
use alloc::vec::Vec;

use crate::fs::vfs::{self, FdTable, InodeRef, O_RDONLY, O_RDWR};
use crate::syscall::errno::*;

use super::Args;

/// AT_FDCWD, the "relative to cwd" dirfd.
pub const AT_FDCWD: i64 = -100;

/// True when `dirfd` names the cwd. Some callers (e.g. busybox's newfstatat
/// wrapper) pass AT_FDCWD as a 32-bit 0xffffff9c instead of the sign-extended
/// -100, so compare the low 32 bits rather than the full signed value.
pub fn dirfd_is_cwd(dirfd: i64) -> bool {
    dirfd as u32 == AT_FDCWD as u32
}

pub struct Proc {
    pub root: InodeRef,
    pub fds: FdTable,
    /// Always absolute, never ends in '/' (except the root itself).
    pub cwd: String,
}

impl Proc {
    /// The copy a fork child gets: same root and cwd, every fd duplicated
    /// (sharing pipes).
    pub fn fork_clone(&self) -> Proc {
        Proc { root: self.root.clone(), fds: self.fds.fork_clone(), cwd: self.cwd.clone() }
    }
}

/// Point this CPU's fd-table view at `p` (the scheduler, on every switch).
pub fn set_current(p: *mut Proc) {
    // SAFETY: the scheduler writes this CPU's slot on every switch.
    crate::arch::smp::this().proc_files = p;
}

/// `path` made absolute against the cwd (not normalised).
pub fn absolute(p: &Proc, path: &str) -> String {
    if path.starts_with('/') {
        return path.to_string();
    }
    let mut s = p.cwd.clone();
    if !s.ends_with('/') {
        s.push('/');
    }
    s.push_str(path);
    s
}

/// Build /init's files: the VFS tree from the initramfs, fds 0-2 on the
/// console, cwd "/".
pub fn init(root_node: &crate::fs::Node) -> Proc {
    let root = vfs::from_node(root_node);
    // The initramfs root shows up as 0777 on Linux.
    root.borrow_mut().mode = vfs::S_IFDIR | 0o1777;
    let mut fds = FdTable::new();
    let console = vfs::resolve(&root, "/dev/console").unwrap_or_else(vfs::console_inode);
    for _ in 0..3 {
        fds.insert(vfs::OpenFile::new(console.clone(), O_RDWR));
    }
    Proc { root, fds, cwd: "/".to_string() }
}

/// Run `f` with the running task's files.
pub fn with<T>(f: impl FnOnce(&mut Proc) -> T) -> T {
    // SAFETY: the pointer is this CPU's running task's boxed files.
    match unsafe { crate::arch::smp::this().proc_files.as_mut() } {
        Some(p) => f(p),
        None => panic!("proc::with before /init"),
    }
}

/// The resolved inode for `fd` as a directory fd for `openat`-style calls:
/// AT_FDCWD means the cwd, anything else must be an open directory.
pub fn dir_inode(p: &Proc, dirfd: i64, path: &str) -> Result<InodeRef, isize> {
    let base = if dirfd == AT_FDCWD {
        vfs::resolve(&p.root, &p.cwd).ok_or(ENOENT)?
    } else {
        let of = p.fds.get(dirfd as u32).ok_or(EBADF)?;
        of.inode.clone()
    };
    if path.is_empty() {
        return Ok(base);
    }
    let full = if path.starts_with('/') {
        path.to_string()
    } else {
        let mut s = p.cwd.clone();
        if !s.ends_with('/') {
            s.push('/');
        }
        s.push_str(path);
        s
    };
    vfs::resolve(&p.root, &full).ok_or(ENOENT)
}

/// Copy a NUL-terminated string out of user memory.
pub fn user_path(ptr: usize) -> Result<String, isize> {
    let mut v = Vec::new();
    let mut i = 0;
    loop {
        let mut b = [0u8; 1];
        let r = crate::uaccess::copy_from_user(b.as_mut_ptr(), ptr + i, 1);
        if r != 0 {
            return Err(r);
        }
        if b[0] == 0 {
            return Ok(String::from_utf8_lossy(&v).into_owned());
        }
        v.push(b[0]);
        i += 1;
        if i > 4096 {
            return Err(ENAMETOOLONG);
        }
    }
}

/// The fd table entry for `fd`, or -EBADF.
pub fn fd_of(p: &Proc, fd: i64) -> Result<u32, isize> {
    if fd < 0 {
        return Err(EBADF);
    }
    let u = fd as u32;
    if p.fds.get(u).is_none() {
        return Err(EBADF);
    }
    Ok(u)
}

/// A snapshot of the args, for callers that want them named.
#[allow(dead_code)]
pub fn arg(i: usize, args: &Args) -> usize {
    match i {
        0 => args.a0,
        1 => args.a1,
        2 => args.a2,
        3 => args.a3,
        4 => args.a4,
        _ => args.a5,
    }
}
/// Look `path` up relative to `dirfd` (AT_FDCWD = the cwd), following a final symlink unless
/// `nofollow`. An empty path -> ENOENT. Absolute paths ignore `dirfd`; a relative path with a
/// bad `dirfd` -> EBADF.
pub fn lookup(p: &Proc, dirfd: i64, path: &str, nofollow: bool) -> Result<InodeRef, isize> {
    if path.is_empty() {
        return Err(ENOENT);
    }
    if path.starts_with('/') {
        return vfs::resolve_noFollow(&p.root, path, nofollow);
    }
    if dirfd != AT_FDCWD {
        let of = p.fds.get(fd_of(p, dirfd)? as u32).unwrap();
        if !matches!(of.inode.borrow().kind, vfs::InodeKind::Dir) {
            return Err(ENOTDIR);
        }
        // Directories carry no path back to the root, so resolve the walk from the dirfd's
        // inode as if it were the root of the lookup.
        return vfs::resolve_noFollow(&of.inode, path, nofollow);
    }
    let mut full = p.cwd.clone();
    if !full.ends_with('/') {
        full.push('/');
    }
    full.push_str(path);
    vfs::resolve_noFollow(&p.root, &full, nofollow)
}
