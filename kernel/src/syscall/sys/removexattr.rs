//! removexattr(2), x86-64 syscall 197. Linux: https://man7.org/linux/man-pages/man2/removexattr.2.html
//! Stub: returns -ENOSYS. Its parity item is `removexattr` (ref/sysfuzz/gen/removexattr.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
