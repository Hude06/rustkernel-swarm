//! bind(2), x86-64 syscall 49. Linux: https://man7.org/linux/man-pages/man2/bind.2.html
//! Stub: returns -ENOSYS. Its parity item is `bind` (ref/sysfuzz/gen/bind.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
