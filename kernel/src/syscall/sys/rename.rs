//! rename(2), x86-64 syscall 82. Linux: https://man7.org/linux/man-pages/man2/rename.2.html
//! Stub: returns -ENOSYS. Its parity item is `rename` (ref/sysfuzz/gen/rename.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
