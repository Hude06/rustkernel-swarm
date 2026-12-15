//! chroot(2), x86-64 syscall 161. Linux: https://man7.org/linux/man-pages/man2/chroot.2.html
//!
//! Sets the process root to the resolved directory. A missing path is
//! ENOENT; a non-directory is ENOTDIR. The cwd is not changed, as Linux does
//! not change it either.

use crate::fs::vfs;
use crate::syscall::at;
use crate::syscall::errno::*;
use crate::syscall::{proc, Args};

pub fn call(args: &Args) -> isize {
    let path = match at::user_path(args.a0) {
        Ok(p) => p,
        Err(e) => return -e,
    };
    proc::with(|p| {
        let full = match at::abs_path(p, proc::AT_FDCWD, &path) {
            Ok(f) => f,
            Err(e) => return -e,
        };
        let inode = match vfs::resolve_e(&p.root, &full) {
            Ok(i) => i,
            Err(e) => return -e,
        };
        if !matches!(inode.borrow().kind, vfs::InodeKind::Dir) {
            return -ENOTDIR;
        }
        p.root = inode;
        0
    })
}