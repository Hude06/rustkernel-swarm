//! getrusage(2), x86-64 syscall 98. Linux: https://man7.org/linux/man-pages/man2/getrusage.2.html
//! Stub: returns -ENOSYS. Its parity item is `getrusage` (ref/sysfuzz/gen/getrusage.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
