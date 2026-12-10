//! openat(2), x86-64 syscall 257. Linux: https://man7.org/linux/man-pages/man2/openat.2.html
//! Stub: returns -ENOSYS. Its parity item is `openat` (ref/sysfuzz/gen/openat.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
