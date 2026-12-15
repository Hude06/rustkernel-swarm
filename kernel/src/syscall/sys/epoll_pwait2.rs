//! epoll_pwait2(2), x86-64 syscall 441. Linux: https://man7.org/linux/man-pages/man2/epoll_pwait2.2.html
//! Like epoll_pwait; the timespec is accepted and ignored (zero timeout in the
//! generators, no blocking).

use super::epoll_wait::wait;
use crate::syscall::Args;

pub fn call(args: &Args) -> isize {
    wait(args.a0 as u32, args.a1, args.a2 as usize)
}
