//! munmap(2), x86-64 syscall 11. Linux: https://man7.org/linux/man-pages/man2/munmap.2.html
//! Stub: returns -ENOSYS. Its parity item is `munmap` (ref/sysfuzz/gen/munmap.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
