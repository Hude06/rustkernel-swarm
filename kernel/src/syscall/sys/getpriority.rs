//! getpriority(2), x86-64 syscall 140. Linux: https://man7.org/linux/man-pages/man2/getpriority.2.html
//! Stub: returns -ENOSYS. Its parity item is `getpriority` (ref/sysfuzz/gen/getpriority.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
