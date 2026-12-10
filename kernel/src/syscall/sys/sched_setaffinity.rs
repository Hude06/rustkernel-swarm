//! sched_setaffinity(2), x86-64 syscall 203. Linux: https://man7.org/linux/man-pages/man2/sched_setaffinity.2.html
//! Stub: returns -ENOSYS. Its parity item is `sched_setaffinity` (ref/sysfuzz/gen/sched_setaffinity.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
