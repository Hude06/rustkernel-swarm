//! alarm(2), x86-64 syscall 37. Linux: https://man7.org/linux/man-pages/man2/alarm.2.html
//!
//! Sets (or cancels, secs == 0) a one-shot SIGALRM `secs` from now and
//! returns the whole seconds left of the previous alarm.

use crate::proc;
use crate::syscall::Args;

pub fn call(args: &Args) -> isize {
    let secs = args.a0 as u64;
    let prev = proc::with(|p| {
        let t = crate::task::current();
        let old = t.timer_us;
        t.timer_us = secs * 1_000_000;
        old
    });
    ((prev + 999_999) / 1_000_000) as isize
}
