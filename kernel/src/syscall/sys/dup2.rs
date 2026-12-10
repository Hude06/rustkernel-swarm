//! dup2(2), x86-64 syscall 33. Linux: https://man7.org/linux/man-pages/man2/dup2.2.html
//! Stub: returns -ENOSYS. Its parity item is `dup2` (ref/sysfuzz/gen/dup2.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
