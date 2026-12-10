//! pkey_alloc(2), x86-64 syscall 330. Linux: https://man7.org/linux/man-pages/man2/pkey_alloc.2.html
//! Stub: returns -ENOSYS. Its parity item is `pkey_alloc` (ref/sysfuzz/gen/pkey_alloc.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
