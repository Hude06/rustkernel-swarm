//! nanosleep(2), x86-64 syscall 35. Linux: https://man7.org/linux/man-pages/man2/nanosleep.2.html
//! Stub: returns -ENOSYS. Its parity item is `nanosleep` (ref/sysfuzz/gen/nanosleep.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
