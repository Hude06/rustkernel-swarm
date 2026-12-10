//! setsockopt(2), x86-64 syscall 54. Linux: https://man7.org/linux/man-pages/man2/setsockopt.2.html
//! Stub: returns -ENOSYS. Its parity item is `setsockopt` (ref/sysfuzz/gen/setsockopt.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
