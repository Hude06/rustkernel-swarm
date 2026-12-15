//! fsync(2), x86-64 syscall 74. Linux: https://man7.org/linux/man-pages/man2/fsync.2.html
//!
//! The VFS has no write-back cache to flush, so a valid fd always succeeds.

use crate::syscall::{errno::*, proc, Args};

pub fn call(args: &Args) -> isize {
    let fd = args.a0 as i32 as i64;
    match proc::with(|p| proc::fd_of(p, fd)) {
        Ok(_) => 0,
        Err(e) => -e,
    }
}
