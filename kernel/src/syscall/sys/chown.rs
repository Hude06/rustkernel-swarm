//! chown(2), x86-64 syscall 92. Linux: https://man7.org/linux/man-pages/man2/chown.2.html
//! Stub: returns -ENOSYS. Its parity item is `chown` (ref/sysfuzz/gen/chown.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
