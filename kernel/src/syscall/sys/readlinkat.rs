//! readlinkat(2), x86-64 syscall 267. Linux: https://man7.org/linux/man-pages/man2/readlinkat.2.html
//! Stub: returns -ENOSYS. Its parity item is `readlinkat` (ref/sysfuzz/gen/readlinkat.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
