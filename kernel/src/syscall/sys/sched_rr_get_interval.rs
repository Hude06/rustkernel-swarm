//! sched_rr_get_interval(2), x86-64 syscall 148. Linux: https://man7.org/linux/man-pages/man2/sched_rr_get_interval.2.html
//! Stub: returns -ENOSYS. Its parity item is `sched_rr_get_interval` (ref/sysfuzz/gen/sched_rr_get_interval.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
