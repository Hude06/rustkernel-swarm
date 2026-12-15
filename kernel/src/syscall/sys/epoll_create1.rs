//! epoll_create1(2), x86-64 syscall 291. Linux: https://man7.org/linux/man-pages/man2/epoll_create1.2.html
//! Only EPOLL_CLOEXEC (0x80000) is accepted; any other flag is EINVAL.

use super::epoll_create::create;
use crate::syscall::Args;

const EPOLL_CLOEXEC: i64 = 0x80000;

pub fn call(args: &Args) -> isize {
    let flags = args.a0 as i64;
    if flags & !EPOLL_CLOEXEC != 0 {
        return -crate::syscall::errno::EINVAL;
    }
    create(1, flags & EPOLL_CLOEXEC != 0)
}
