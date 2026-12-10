//! chmod(2), x86-64 syscall 90. Linux: https://man7.org/linux/man-pages/man2/chmod.2.html
//! Stub: returns -ENOSYS. Its parity item is `chmod` (ref/sysfuzz/gen/chmod.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
