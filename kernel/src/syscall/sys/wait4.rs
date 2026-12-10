//! wait4(2), x86-64 syscall 61. Linux: https://man7.org/linux/man-pages/man2/wait4.2.html
//! Stub: returns -ENOSYS. Its parity item is `wait4` (ref/sysfuzz/gen/wait4.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
