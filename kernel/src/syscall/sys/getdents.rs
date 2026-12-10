//! getdents(2), x86-64 syscall 78. Linux: https://man7.org/linux/man-pages/man2/getdents.2.html
//! Stub: returns -ENOSYS. Its parity item is `getdents` (ref/sysfuzz/gen/getdents.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
