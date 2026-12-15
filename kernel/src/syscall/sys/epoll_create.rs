//! epoll_create(2), x86-64 syscall 213. Linux: https://man7.org/linux/man-pages/man2/epoll_create.2.html
//!
//! Legacy form of epoll_create1(2): size must be > 0 (else -EINVAL), the
//! value itself is ignored. Flags are 0.

use crate::syscall::Args;

pub fn call(args: &Args) -> isize {
    if args.a0 <= 0 {
        return -crate::syscall::errno::EINVAL;
    }
    super::epoll_create1::epoll_create1(0)
}
