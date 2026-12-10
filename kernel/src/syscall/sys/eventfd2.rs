//! eventfd2(2), x86-64 syscall 290. Linux: https://man7.org/linux/man-pages/man2/eventfd2.2.html
//! Stub: returns -ENOSYS. Its parity item is `eventfd2` (ref/sysfuzz/gen/eventfd2.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
