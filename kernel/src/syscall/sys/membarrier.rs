//! membarrier(2), x86-64 syscall 324. Linux: https://man7.org/linux/man-pages/man2/membarrier.2.html
//! Stub: returns -ENOSYS. Its parity item is `membarrier` (ref/sysfuzz/gen/membarrier.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
