//! mkdirat(2), x86-64 syscall 258. Linux: https://man7.org/linux/man-pages/man2/mkdirat.2.html
//! Stub: returns -ENOSYS. Its parity item is `mkdirat` (ref/sysfuzz/gen/mkdirat.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
