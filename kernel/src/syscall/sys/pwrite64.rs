//! pwrite64(2), x86-64 syscall 18. Linux: https://man7.org/linux/man-pages/man2/pwrite64.2.html
//! Stub: returns -ENOSYS. Its parity item is `pwrite64` (ref/sysfuzz/gen/pwrite64.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
