//! execve(2), x86-64 syscall 59. Linux: https://man7.org/linux/man-pages/man2/execve.2.html
//! Stub: returns -ENOSYS. Its parity item is `execve` (ref/sysfuzz/gen/execve.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
