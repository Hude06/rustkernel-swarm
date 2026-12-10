//! fsync(2), x86-64 syscall 74. Linux: https://man7.org/linux/man-pages/man2/fsync.2.html
//! Stub: returns -ENOSYS. Its parity item is `fsync` (ref/sysfuzz/gen/fsync.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
