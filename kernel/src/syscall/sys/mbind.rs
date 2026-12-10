//! mbind(2), x86-64 syscall 237. Linux: https://man7.org/linux/man-pages/man2/mbind.2.html
//! Stub: returns -ENOSYS. Its parity item is `mbind` (ref/sysfuzz/gen/mbind.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
