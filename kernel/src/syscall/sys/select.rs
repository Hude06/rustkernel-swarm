//! select(2), x86-64 syscall 23. Linux: https://man7.org/linux/man-pages/man2/select.2.html
//! Stub: returns -ENOSYS. Its parity item is `select` (ref/sysfuzz/gen/select.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
