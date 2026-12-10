//! madvise(2), x86-64 syscall 28. Linux: https://man7.org/linux/man-pages/man2/madvise.2.html
//! Stub: returns -ENOSYS. Its parity item is `madvise` (ref/sysfuzz/gen/madvise.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
