//! pkey_free(2), x86-64 syscall 331. Linux: https://man7.org/linux/man-pages/man2/pkey_free.2.html
//! Stub: returns -ENOSYS. Its parity item is `pkey_free` (ref/sysfuzz/gen/pkey_free.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
