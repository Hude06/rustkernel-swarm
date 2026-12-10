//! lstat(2), x86-64 syscall 6. Linux: https://man7.org/linux/man-pages/man2/lstat.2.html
//! Stub: returns -ENOSYS. Its parity item is `lstat` (ref/sysfuzz/gen/lstat.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
