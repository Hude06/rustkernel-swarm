//! settimeofday(2), x86-64 syscall 164. Linux: https://man7.org/linux/man-pages/man2/settimeofday.2.html
//! Stub: returns -ENOSYS. Its parity item is `settimeofday` (ref/sysfuzz/gen/settimeofday.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
