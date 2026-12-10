//! futex_wake(2), x86-64 syscall 454. Linux: https://man7.org/linux/man-pages/man2/futex_wake.2.html
//! Stub: returns -ENOSYS. Its parity item is `futex_wake` (ref/sysfuzz/gen/futex_wake.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
