//! eventfd(2), x86-64 syscall 284. Linux: https://man7.org/linux/man-pages/man2/eventfd.2.html
//! Stub: returns -ENOSYS. Its parity item is `eventfd` (ref/sysfuzz/gen/eventfd.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
