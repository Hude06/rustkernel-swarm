//! epoll_create(2), x86-64 syscall 213. Linux: https://man7.org/linux/man-pages/man2/epoll_create.2.html
//! The size argument must be positive (Linux ignores its value); 0 is EINVAL.

use crate::fs::socket::Epoll;
use crate::fs::vfs::{O_CLOEXEC, O_RDWR, OpenFile};
use crate::syscall::errno::*;
use crate::syscall::{proc, Args};

pub fn create(size: i64, cloexec: bool) -> isize {
    if size <= 0 {
        return -EINVAL;
    }
    let flags = O_RDWR | if cloexec { O_CLOEXEC } else { 0 };
    proc::with(|p| p.fds.insert(OpenFile::epoll_of(Epoll::new(), flags))) as isize
}

pub fn call(args: &Args) -> isize {
    create(args.a0 as i64, false)
}
