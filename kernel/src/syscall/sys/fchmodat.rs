//! fchmodat(2), x86-64 syscall 268. Linux: https://man7.org/linux/man-pages/man2/fchmodat.2.html
//! Stub: returns -ENOSYS. Its parity item is `fchmodat` (ref/sysfuzz/gen/fchmodat.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
