//! memfd_secret(2), x86-64 syscall 447. Linux: https://man7.org/linux/man-pages/man2/memfd_secret.2.html
//! Stub: returns -ENOSYS. Its parity item is `memfd_secret` (ref/sysfuzz/gen/memfd_secret.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
