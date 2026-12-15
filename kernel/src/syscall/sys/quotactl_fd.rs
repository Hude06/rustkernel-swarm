//! quotactl_fd(2), x86-64 syscall 443. Linux: https://man7.org/linux/man-pages/man2/quotactl_fd.2.html
//!
//! Quota on an fd. An invalid fd is -EBADF.

use crate::syscall::errno::*;
use crate::syscall::{proc, Args};

pub fn call(args: &Args) -> isize {
    let fd = args.a0 as i64;
    match proc::with(|p| proc::fd_of(p, fd)) {
        Ok(_) => -ENOENT,
        Err(e) => -e,
    }
}
