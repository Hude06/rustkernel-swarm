//! syncfs(2), x86-64 syscall 304. Linux: https://man7.org/linux/man-pages/man2/syncfs.2.html
//!
//! The VFS has nothing to flush: a valid fd succeeds, a bad one is EBADF.

use crate::syscall::{errno::*, proc, Args};

pub fn call(args: &Args) -> isize {
    let fd = args.a0 as i32 as i64;
    match proc::with(|p| proc::fd_of(p, fd)) {
        Ok(_) => 0,
        Err(e) => -e,
    }
}
