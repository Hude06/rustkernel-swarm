//! accept4(2), x86-64 syscall 288. Linux: https://man7.org/linux/man-pages/man2/accept4.2.html
//! Stub: returns -ENOSYS. Its parity item is `accept4` (ref/sysfuzz/gen/accept4.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
