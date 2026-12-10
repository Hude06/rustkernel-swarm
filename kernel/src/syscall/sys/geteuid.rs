//! geteuid(2), x86-64 syscall 107. Linux: https://man7.org/linux/man-pages/man2/geteuid.2.html
//! Stub: returns -ENOSYS. Its parity item is `geteuid` (ref/sysfuzz/gen/geteuid.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
