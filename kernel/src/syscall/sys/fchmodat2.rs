//! fchmodat2(2), x86-64 syscall 452. Linux: https://man7.org/linux/man-pages/man2/fchmodat2.2.html
//! Stub: returns -ENOSYS. Its parity item is `fchmodat2` (ref/sysfuzz/gen/fchmodat2.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
