//! swapoff(2), x86-64 syscall 168. Linux: https://man7.org/linux/man-pages/man2/swapoff.2.html
//! Stub: returns -ENOSYS. Its parity item is `swapoff` (ref/sysfuzz/gen/swapoff.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
