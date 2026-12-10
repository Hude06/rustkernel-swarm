//! capset(2), x86-64 syscall 126. Linux: https://man7.org/linux/man-pages/man2/capset.2.html
//! Stub: returns -ENOSYS. Its parity item is `capset` (ref/sysfuzz/gen/capset.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
