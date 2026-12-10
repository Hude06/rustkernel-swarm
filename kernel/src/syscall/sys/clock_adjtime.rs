//! clock_adjtime(2), x86-64 syscall 305. Linux: https://man7.org/linux/man-pages/man2/clock_adjtime.2.html
//! Stub: returns -ENOSYS. Its parity item is `clock_adjtime` (ref/sysfuzz/gen/clock_adjtime.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
