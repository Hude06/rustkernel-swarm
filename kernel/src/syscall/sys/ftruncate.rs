//! ftruncate(2), x86-64 syscall 77. Linux: https://man7.org/linux/man-pages/man2/ftruncate.2.html
//! Stub: returns -ENOSYS. Its parity item is `ftruncate` (ref/sysfuzz/gen/ftruncate.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
