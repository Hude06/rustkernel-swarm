//! futimesat(2), x86-64 syscall 261. Linux: https://man7.org/linux/man-pages/man2/futimesat.2.html
//! Stub: returns -ENOSYS. Its parity item is `futimesat` (ref/sysfuzz/gen/futimesat.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
