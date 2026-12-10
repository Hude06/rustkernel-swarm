//! sched_setscheduler(2), x86-64 syscall 144. Linux: https://man7.org/linux/man-pages/man2/sched_setscheduler.2.html
//! Stub: returns -ENOSYS. Its parity item is `sched_setscheduler` (ref/sysfuzz/gen/sched_setscheduler.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
