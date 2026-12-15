//! epoll_create1(2), x86-64 syscall 291. Linux: https://man7.org/linux/man-pages/man2/epoll_create1.2.html
//!
//! Creates an epoll instance and returns its fd. Only EPOLL_CLOEXEC and
//! EPOLL_NONBLOCK are valid flags; anything else is -EINVAL.

use crate::fs::vfs::{O_CLOEXEC, O_NONBLOCK};
use crate::syscall::{errno::*, proc, Args};

pub const EPOLL_CLOEXEC: u32 = 0x80000;
pub const EPOLL_NONBLOCK: u32 = 0x800;

pub fn call(args: &Args) -> isize {
    epoll_create1(args.a0 as u32)
}

/// Shared by epoll_create(2) and epoll_create1(2): same checks, same object.
pub fn epoll_create1(flags: u32) -> isize {
    if flags & !(EPOLL_CLOEXEC | EPOLL_NONBLOCK) != 0 {
        return -EINVAL;
    }
    let of = crate::fs::vfs::OpenFile::new_epoll(flags);
    proc::with(|p| p.fds.insert(of) as isize)
}
