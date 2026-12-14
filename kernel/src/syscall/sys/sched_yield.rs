//! sched_yield(2), x86-64 syscall 24. Linux: https://man7.org/linux/man-pages/man2/sched_yield.2.html
//!
//! The kernel is single-tasked, so there is no other runnable task to yield to;
//! Linux returns 0.

use crate::syscall::Args;

pub fn call(_args: &Args) -> isize {
    0
}