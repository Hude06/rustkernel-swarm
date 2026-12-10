//! preadv2(2), x86-64 syscall 327. Linux: https://man7.org/linux/man-pages/man2/preadv2.2.html
//! Stub: returns -ENOSYS. Its parity item is `preadv2` (ref/sysfuzz/gen/preadv2.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
