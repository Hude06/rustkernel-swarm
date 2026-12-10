//! sched_get_priority_min(2), x86-64 syscall 147. Linux: https://man7.org/linux/man-pages/man2/sched_get_priority_min.2.html
//! Stub: returns -ENOSYS. Its parity item is `sched_get_priority_min` (ref/sysfuzz/gen/sched_get_priority_min.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
