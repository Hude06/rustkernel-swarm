//! sched_yield(2), x86-64 syscall 24. Linux: https://man7.org/linux/man-pages/man2/sched_yield.2.html
//! Stub: returns -ENOSYS. Its parity item is `sched_yield` (ref/sysfuzz/gen/sched_yield.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
