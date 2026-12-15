//! fchdir(2), x86-64 syscall 81. Linux: https://man7.org/linux/man-pages/man2/fchdir.2.html
//!
//! Changes the cwd to the directory `fd` names. A non-directory fd is
//! ENOTDIR, a missing one EBADF.

use crate::fs::vfs;
use crate::syscall::{errno::*, proc, Args};

pub fn call(args: &Args) -> isize {
    let fd = args.a0 as i64;
    proc::with(|p| -> isize {
        let u = match proc::fd_of(p, fd) {
            Ok(u) => u,
            Err(e) => return -e,
        };
        let inode = p.fds.get(u).unwrap().inode.clone();
        if !matches!(inode.borrow().kind, vfs::InodeKind::Dir) {
            return -ENOTDIR;
        }
        match vfs::path_of(&p.root, &inode) {
            Some(path) => {
                p.cwd = path;
                0
            }
            None => -ENOENT,
        }
    })
}
