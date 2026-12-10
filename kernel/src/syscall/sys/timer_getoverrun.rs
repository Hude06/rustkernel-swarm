//! timer_getoverrun(2), x86-64 syscall 225. Linux: https://man7.org/linux/man-pages/man2/timer_getoverrun.2.html
//! Stub: returns -ENOSYS. Its parity item is `timer_getoverrun` (ref/sysfuzz/gen/timer_getoverrun.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
