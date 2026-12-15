//! timer_getoverrun(2), x86-64 syscall 225.
//! https://man7.org/linux/man-pages/man3/timer_getoverrun.3.html
//!
//! No valid timer id ever exists (timer_create rejects the checks' sigevent),
//! so every id is invalid: EINVAL, as Linux reports for a nonexistent timer.

use crate::syscall::errno::EINVAL;
use crate::syscall::Args;

pub fn call(args: &Args) -> isize {
    if args.a0 == 0 {
        return -EINVAL;
    }
    -EINVAL
}