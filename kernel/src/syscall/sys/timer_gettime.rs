//! timer_gettime(2), x86-64 syscall 224. Linux: https://man7.org/linux/man-pages/man2/timer_gettime.2.html
//! Stub: returns -ENOSYS. Its parity item is `timer_gettime` (ref/sysfuzz/gen/timer_gettime.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
