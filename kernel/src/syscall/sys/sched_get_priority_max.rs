//! sched_get_priority_max(2), x86-64 syscall 146. Linux: https://man7.org/linux/man-pages/man3/sched_get_priority_max.3.html
//!
//! SCHED_OTHER's maximum priority is 0; the real-time policies peak at 99.
//! An unknown policy is -EINVAL.

use crate::syscall::Args;

pub fn call(args: &Args) -> isize {
    match args.a0 {
        0 => 0,
        1 | 2 => 99,
        _ => -crate::syscall::errno::EINVAL,
    }
}
