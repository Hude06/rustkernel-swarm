//! times(2), x86-64 syscall 100. Linux: https://man7.org/linux/man-pages/man2/times.2.html
//! Stub: returns -ENOSYS. Its parity item is `times` (ref/sysfuzz/gen/times.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
