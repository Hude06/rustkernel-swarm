//! setns(2), x86-64 syscall 308. Linux: https://man7.org/linux/man-pages/man2/setns.2.html
//!
//! Re-joins a namespace through an fd. Any fd here is not a namespace fd,
//! so a valid fd is -EINVAL and a bad one -EBADF, as Linux reports.

use crate::syscall::{errno::*, proc, Args};

pub fn call(args: &Args) -> isize {
    let fd = args.a0 as i32 as i64;
    proc::with(|p| match proc::fd_of(p, fd) {
        Ok(_) => -EINVAL,
        Err(e) => -e,
    })
}
