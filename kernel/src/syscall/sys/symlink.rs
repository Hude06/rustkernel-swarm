//! symlink(2), x86-64 syscall 88. Linux: https://man7.org/linux/man-pages/man2/symlink.2.html
//! Stub: returns -ENOSYS. Its parity item is `symlink` (ref/sysfuzz/gen/symlink.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
