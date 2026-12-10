//! pwritev2(2), x86-64 syscall 328. Linux: https://man7.org/linux/man-pages/man2/pwritev2.2.html
//! Stub: returns -ENOSYS. Its parity item is `pwritev2` (ref/sysfuzz/gen/pwritev2.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
