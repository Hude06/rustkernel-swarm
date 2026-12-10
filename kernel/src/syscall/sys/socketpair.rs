//! socketpair(2), x86-64 syscall 53. Linux: https://man7.org/linux/man-pages/man2/socketpair.2.html
//! Stub: returns -ENOSYS. Its parity item is `socketpair` (ref/sysfuzz/gen/socketpair.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
