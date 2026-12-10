//! rmdir(2), x86-64 syscall 84. Linux: https://man7.org/linux/man-pages/man2/rmdir.2.html
//! Stub: returns -ENOSYS. Its parity item is `rmdir` (ref/sysfuzz/gen/rmdir.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
