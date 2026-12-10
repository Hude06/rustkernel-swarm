//! flock(2), x86-64 syscall 73. Linux: https://man7.org/linux/man-pages/man2/flock.2.html
//! Stub: returns -ENOSYS. Its parity item is `flock` (ref/sysfuzz/gen/flock.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
