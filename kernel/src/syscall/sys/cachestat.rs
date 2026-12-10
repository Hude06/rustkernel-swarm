//! cachestat(2), x86-64 syscall 451. Linux: https://man7.org/linux/man-pages/man2/cachestat.2.html
//! Stub: returns -ENOSYS. Its parity item is `cachestat` (ref/sysfuzz/gen/cachestat.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
