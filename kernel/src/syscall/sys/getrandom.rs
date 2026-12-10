//! getrandom(2), x86-64 syscall 318. Linux: https://man7.org/linux/man-pages/man2/getrandom.2.html
//! Stub: returns -ENOSYS. Its parity item is `getrandom` (ref/sysfuzz/gen/getrandom.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
