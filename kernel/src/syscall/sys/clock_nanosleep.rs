//! clock_nanosleep(2), x86-64 syscall 230. Linux: https://man7.org/linux/man-pages/man2/clock_nanosleep.2.html
//! Stub: returns -ENOSYS. Its parity item is `clock_nanosleep` (ref/sysfuzz/gen/clock_nanosleep.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
