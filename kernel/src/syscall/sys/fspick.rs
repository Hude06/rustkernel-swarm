//! fspick(2), x86-64 syscall 433. Linux: https://man7.org/linux/man-pages/man2/fspick.2.html
//! Stub: returns -ENOSYS. Its parity item is `fspick` (ref/sysfuzz/gen/fspick.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
