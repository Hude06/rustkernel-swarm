//! accept(2), x86-64 syscall 43. Linux: https://man7.org/linux/man-pages/man2/accept.2.html
//! Stub: returns -ENOSYS. Its parity item is `accept` (ref/sysfuzz/gen/accept.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
