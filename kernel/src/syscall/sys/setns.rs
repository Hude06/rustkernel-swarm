//! setns(2), x86-64 syscall 308. Linux: https://man7.org/linux/man-pages/man2/setns.2.html
//!
//! Joins a namespace by fd. An invalid fd is -EBADF.

use crate::syscall::errno::*;
use crate::syscall::{proc, Args};

pub fn call(args: &Args) -> isize {
    let fd = args.a0 as i64;
    match proc::with(|p| proc::fd_of(p, fd)) {
        Ok(_) => 0,
        Err(e) => -e,
    }
}
