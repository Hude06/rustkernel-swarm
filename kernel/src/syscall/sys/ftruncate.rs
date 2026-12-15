//! ftruncate(2), x86-64 syscall 77. Linux: https://man7.org/linux/man-pages/man2/ftruncate.2.html
//!
//! truncate by fd; a directory fd is EISDIR.

use crate::fs::vfs;
use crate::syscall::errno::EINVAL;
use crate::syscall::{proc, Args};

pub fn call(args: &Args) -> isize {
    let fd = args.a0 as i32 as i64;
    let len = args.a1;
    proc::with(|p| {
        let u = match proc::fd_of(p, fd) {
            Ok(u) => u,
            Err(e) => return -e,
        };
        let inode = p.fds.get(u).unwrap().inode.clone();
        let mut c = inode.borrow_mut();
        if matches!(c.kind, vfs::InodeKind::Dir) {
            // ftruncate on a directory is EINVAL (path truncate is EISDIR).
            return -crate::syscall::errno::EINVAL;
        }
        // Grow or shrink to `len`, zero-filling any new tail.
        c.data.resize(len, 0);
        c.size = Some(len);
        0
    })
}
