//! symlinkat(2), x86-64 syscall 266. Linux: https://man7.org/linux/man-pages/man2/symlinkat.2.html
//! Stub: returns -ENOSYS. Its parity item is `symlinkat` (ref/sysfuzz/gen/symlinkat.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
