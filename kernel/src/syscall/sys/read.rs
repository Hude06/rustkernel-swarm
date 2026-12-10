//! read(2), x86-64 syscall 0. Linux: https://man7.org/linux/man-pages/man2/read.2.html
//! Stub: returns -ENOSYS. Its parity item is `read` (ref/sysfuzz/gen/read.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
