//! sched_getaffinity(2), x86-64 syscall 204. Linux: https://man7.org/linux/man-pages/man2/sched_getaffinity.2.html
//! Stub: returns -ENOSYS. Its parity item is `sched_getaffinity` (ref/sysfuzz/gen/sched_getaffinity.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
