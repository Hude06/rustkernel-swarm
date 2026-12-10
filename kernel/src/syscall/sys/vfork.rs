//! vfork(2), x86-64 syscall 58. Linux: https://man7.org/linux/man-pages/man2/vfork.2.html
//! Stub: returns -ENOSYS. Its parity item is `vfork` (ref/sysfuzz/gen/vfork.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
