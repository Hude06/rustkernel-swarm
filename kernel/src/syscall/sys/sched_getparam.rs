//! sched_getparam(2), x86-64 syscall 143. Linux: https://man7.org/linux/man-pages/man2/sched_getparam.2.html
//! Stub: returns -ENOSYS. Its parity item is `sched_getparam` (ref/sysfuzz/gen/sched_getparam.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
