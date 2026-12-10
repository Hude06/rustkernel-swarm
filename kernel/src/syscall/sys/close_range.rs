//! close_range(2), x86-64 syscall 436. Linux: https://man7.org/linux/man-pages/man2/close_range.2.html
//! Stub: returns -ENOSYS. Its parity item is `close_range` (ref/sysfuzz/gen/close_range.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
