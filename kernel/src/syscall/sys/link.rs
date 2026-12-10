//! link(2), x86-64 syscall 86. Linux: https://man7.org/linux/man-pages/man2/link.2.html
//! Stub: returns -ENOSYS. Its parity item is `link` (ref/sysfuzz/gen/link.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
