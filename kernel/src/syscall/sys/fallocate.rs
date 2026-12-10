//! fallocate(2), x86-64 syscall 285. Linux: https://man7.org/linux/man-pages/man2/fallocate.2.html
//! Stub: returns -ENOSYS. Its parity item is `fallocate` (ref/sysfuzz/gen/fallocate.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
