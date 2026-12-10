//! clock_getres(2), x86-64 syscall 229. Linux: https://man7.org/linux/man-pages/man2/clock_getres.2.html
//! Stub: returns -ENOSYS. Its parity item is `clock_getres` (ref/sysfuzz/gen/clock_getres.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
