//! faccessat2(2), x86-64 syscall 439. Linux: https://man7.org/linux/man-pages/man2/faccessat2.2.html
//! Stub: returns -ENOSYS. Its parity item is `faccessat2` (ref/sysfuzz/gen/faccessat2.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
