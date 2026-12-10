//! pread64(2), x86-64 syscall 17. Linux: https://man7.org/linux/man-pages/man2/pread64.2.html
//! Stub: returns -ENOSYS. Its parity item is `pread64` (ref/sysfuzz/gen/pread64.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
