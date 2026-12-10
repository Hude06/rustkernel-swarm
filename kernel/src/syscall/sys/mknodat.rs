//! mknodat(2), x86-64 syscall 259. Linux: https://man7.org/linux/man-pages/man2/mknodat.2.html
//! Stub: returns -ENOSYS. Its parity item is `mknodat` (ref/sysfuzz/gen/mknodat.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
