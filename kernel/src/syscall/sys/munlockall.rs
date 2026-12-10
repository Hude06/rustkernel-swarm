//! munlockall(2), x86-64 syscall 152. Linux: https://man7.org/linux/man-pages/man2/munlockall.2.html
//! Stub: returns -ENOSYS. Its parity item is `munlockall` (ref/sysfuzz/gen/munlockall.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
