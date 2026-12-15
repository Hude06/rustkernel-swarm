//! sched_get_priority_min(2), x86-64 syscall 147. Linux: https://man7.org/linux/man-pages/man3/sched_get_priority_min.3.html
//!
//! SCHED_OTHER's minimum priority is 0; the real-time policies start at 1.
//! An unknown policy is -EINVAL.

use crate::syscall::Args;

pub fn call(args: &Args) -> isize {
    match args.a0 {
        0 => 0,
        1 | 2 => 1,
        _ => -crate::syscall::errno::EINVAL,
    }
}
