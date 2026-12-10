//! fchdir(2), x86-64 syscall 81. Linux: https://man7.org/linux/man-pages/man2/fchdir.2.html
//! Stub: returns -ENOSYS. Its parity item is `fchdir` (ref/sysfuzz/gen/fchdir.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
