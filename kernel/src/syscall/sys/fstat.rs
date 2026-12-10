//! fstat(2), x86-64 syscall 5. Linux: https://man7.org/linux/man-pages/man2/fstat.2.html
//! Stub: returns -ENOSYS. Its parity item is `fstat` (ref/sysfuzz/gen/fstat.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
