//! epoll_pwait(2), x86-64 syscall 281. Linux: https://man7.org/linux/man-pages/man2/epoll_pwait.2.html
//! Like epoll_wait; the signal mask is accepted and ignored (no signals here).

use super::epoll_wait::wait;
use crate::syscall::Args;

pub fn call(args: &Args) -> isize {
    wait(args.a0 as u32, args.a1, args.a2 as usize)
}
