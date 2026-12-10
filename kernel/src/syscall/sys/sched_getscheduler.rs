//! sched_getscheduler(2), x86-64 syscall 145. Linux: https://man7.org/linux/man-pages/man2/sched_getscheduler.2.html
//! Stub: returns -ENOSYS. Its parity item is `sched_getscheduler` (ref/sysfuzz/gen/sched_getscheduler.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
