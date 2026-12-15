//! fchdir(2), x86-64 syscall 81. Linux: https://man7.org/linux/man-pages/man2/fchdir.2.html
//!
//! Changes the cwd to the directory an open fd refers to. A non-directory fd
//! is -ENOTDIR, as Linux reports.

use crate::fs::vfs::{self, InodeKind};
use crate::syscall::{errno::*, proc, Args};

pub fn call(args: &Args) -> isize {
    let fd = args.a0 as i32 as i64;
    proc::with(|p| -> Result<isize, isize> {
        let u = match proc::fd_of(p, fd) {
            Ok(u) => u,
            Err(e) => return Err(e),
        };
        let inode = p.fds.get(u).unwrap().inode.clone();
        if !matches!(inode.borrow().kind, InodeKind::Dir) {
            return Err(ENOTDIR);
        }
        match vfs::path_of(&p.root, &inode) {
            Some(path) => {
                p.cwd = path;
                Ok(0)
            }
            // An fd whose inode is not under the root cannot be a cwd.
            None => Err(EBADF),
        }
    })
    .unwrap_or_else(|e: isize| -e)
}