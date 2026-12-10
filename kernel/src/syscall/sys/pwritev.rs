//! pwritev(2), x86-64 syscall 296. Linux: https://man7.org/linux/man-pages/man2/pwritev.2.html
//! Stub: returns -ENOSYS. Its parity item is `pwritev` (ref/sysfuzz/gen/pwritev.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
