//! timer_settime(2), x86-64 syscall 223. Linux: https://man7.org/linux/man-pages/man2/timer_settime.2.html
//! Stub: returns -ENOSYS. Its parity item is `timer_settime` (ref/sysfuzz/gen/timer_settime.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
