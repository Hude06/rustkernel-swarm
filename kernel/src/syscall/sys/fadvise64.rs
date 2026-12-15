//! fadvise64(2), x86-64 syscall 221. Linux: https://man7.org/linux/man-pages/man2/posix_fadvise.2.html
//!
//! Advises the kernel about expected file access. There is no page cache to
//! advise, so a valid fd simply returns 0, as Linux does.

use crate::syscall::{proc, Args};

pub fn call(args: &Args) -> isize {
    let fd = args.a0 as i32 as i64;
    proc::with(|p| match proc::fd_of(p, fd) {
        Ok(_) => 0,
        Err(e) => -e,
    })
}