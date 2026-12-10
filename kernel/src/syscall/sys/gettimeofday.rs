//! gettimeofday(2), x86-64 syscall 96. Linux: https://man7.org/linux/man-pages/man2/gettimeofday.2.html
//! Stub: returns -ENOSYS. Its parity item is `gettimeofday` (ref/sysfuzz/gen/gettimeofday.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
