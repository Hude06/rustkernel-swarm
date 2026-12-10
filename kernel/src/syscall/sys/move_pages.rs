//! move_pages(2), x86-64 syscall 279. Linux: https://man7.org/linux/man-pages/man2/move_pages.2.html
//! Stub: returns -ENOSYS. Its parity item is `move_pages` (ref/sysfuzz/gen/move_pages.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
