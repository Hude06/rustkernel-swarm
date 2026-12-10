//! clone(2), x86-64 syscall 56. Linux: https://man7.org/linux/man-pages/man2/clone.2.html
//! Stub: returns -ENOSYS. Its parity item is `clone` (ref/sysfuzz/gen/clone.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
