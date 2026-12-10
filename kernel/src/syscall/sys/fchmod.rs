//! fchmod(2), x86-64 syscall 91. Linux: https://man7.org/linux/man-pages/man2/fchmod.2.html
//! Stub: returns -ENOSYS. Its parity item is `fchmod` (ref/sysfuzz/gen/fchmod.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
