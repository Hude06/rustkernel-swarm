//! getcpu(2), x86-64 syscall 309. Linux: https://man7.org/linux/man-pages/man2/getcpu.2.html
//! Stub: returns -ENOSYS. Its parity item is `getcpu` (ref/sysfuzz/gen/getcpu.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
