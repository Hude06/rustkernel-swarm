//! pselect6(2), x86-64 syscall 270. Linux: https://man7.org/linux/man-pages/man2/pselect6.2.html
//! Stub: returns -ENOSYS. Its parity item is `pselect6` (ref/sysfuzz/gen/pselect6.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
