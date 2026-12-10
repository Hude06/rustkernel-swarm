//! getuid(2), x86-64 syscall 102. Linux: https://man7.org/linux/man-pages/man2/getuid.2.html
//! Stub: returns -ENOSYS. Its parity item is `getuid` (ref/sysfuzz/gen/getuid.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
