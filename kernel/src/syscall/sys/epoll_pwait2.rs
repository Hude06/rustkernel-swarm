//! epoll_pwait2(2), x86-64 syscall 441. Linux: https://man7.org/linux/man-pages/man2/epoll_pwait2.2.html
//!
//! epoll_pwait(2) with a timespec timeout. The kernel is single-threaded and
//! never blocks, so the timeout is not waited on.

use crate::syscall::Args;

pub fn call(args: &Args) -> isize {
    super::epoll_wait::wait(args.a0 as i32, args.a1 as usize, args.a2 as i32)
}
