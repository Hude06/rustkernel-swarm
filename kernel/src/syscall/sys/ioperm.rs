//! ioperm(2), x86-64 syscall 173. Linux: https://man7.org/linux/man-pages/man2/ioperm.2.html
//! Stub: returns -ENOSYS. Its parity item is `ioperm` (ref/sysfuzz/gen/ioperm.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
