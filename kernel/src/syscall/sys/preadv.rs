//! preadv(2), x86-64 syscall 295. Linux: https://man7.org/linux/man-pages/man2/preadv.2.html
//! Stub: returns -ENOSYS. Its parity item is `preadv` (ref/sysfuzz/gen/preadv.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
