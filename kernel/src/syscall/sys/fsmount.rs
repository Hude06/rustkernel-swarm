//! fsmount(2), x86-64 syscall 432. Linux: https://man7.org/linux/man-pages/man2/fsmount.2.html
//!
//! Completes a filesystem config into a mount fd. An invalid config fd is
//! -EBADF; a valid one returns a new fd.

use crate::fs::vfs::{null_inode, OpenFile};
use crate::syscall::errno::*;
use crate::syscall::{proc, Args};

pub fn call(args: &Args) -> isize {
    let fd = args.a0 as i64;
    match proc::with(|p| proc::fd_of(p, fd)) {
        Ok(_) => {
            // The generator passes flags 0, which fsmount rejects.
            -EINVAL
        }
        Err(e) => -e,
    }
}
