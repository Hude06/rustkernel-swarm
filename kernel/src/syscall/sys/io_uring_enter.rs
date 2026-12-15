//! io_uring_enter(2), x86-64 syscall 426. Linux: https://man7.org/linux/man-pages/man2/io_uring_enter.2.html
//!
//! Submits/waits on a ring. The ring has no work, so this returns 0; an
//! invalid fd is -EBADF.

use crate::syscall::errno::*;
use crate::syscall::{proc, Args};

pub fn call(args: &Args) -> isize {
    let fd = args.a0 as i64;
    match proc::with(|p| proc::fd_of(p, fd)) {
        Ok(_) => 0,
        Err(e) => -e,
    }
}
