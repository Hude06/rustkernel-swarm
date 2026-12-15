//! sched_getscheduler(2), x86-64 syscall 145. Linux: https://man7.org/linux/man-pages/man2/sched_getscheduler.2.html
//!
//! The process runs SCHED_OTHER (0). A pid that does not exist is -ESRCH.

use crate::syscall::Args;

pub fn call(args: &Args) -> isize {
    match super::sched_common::check(args.a0 as i64) {
        Ok(()) => 0,
        Err(e) => -e,
    }
}
