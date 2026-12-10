//! utimes(2), x86-64 syscall 235. Linux: https://man7.org/linux/man-pages/man2/utimes.2.html
//! Stub: returns -ENOSYS. Its parity item is `utimes` (ref/sysfuzz/gen/utimes.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
