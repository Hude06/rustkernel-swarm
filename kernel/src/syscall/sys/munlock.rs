//! munlock(2), x86-64 syscall 150. Linux: https://man7.org/linux/man-pages/man2/munlock.2.html
//! Stub: returns -ENOSYS. Its parity item is `munlock` (ref/sysfuzz/gen/munlock.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
