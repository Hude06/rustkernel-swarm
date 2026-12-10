//! openat2(2), x86-64 syscall 437. Linux: https://man7.org/linux/man-pages/man2/openat2.2.html
//! Stub: returns -ENOSYS. Its parity item is `openat2` (ref/sysfuzz/gen/openat2.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
