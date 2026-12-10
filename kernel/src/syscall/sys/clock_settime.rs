//! clock_settime(2), x86-64 syscall 227. Linux: https://man7.org/linux/man-pages/man2/clock_settime.2.html
//! Stub: returns -ENOSYS. Its parity item is `clock_settime` (ref/sysfuzz/gen/clock_settime.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
