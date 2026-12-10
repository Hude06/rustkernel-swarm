//! pkey_mprotect(2), x86-64 syscall 329. Linux: https://man7.org/linux/man-pages/man2/pkey_mprotect.2.html
//! Stub: returns -ENOSYS. Its parity item is `pkey_mprotect` (ref/sysfuzz/gen/pkey_mprotect.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
