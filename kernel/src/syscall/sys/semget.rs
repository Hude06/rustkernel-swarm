//! semget(2), x86-64 syscall 64. Linux: https://man7.org/linux/man-pages/man2/semget.2.html
//! Stub: returns -ENOSYS. Its parity item is `semget` (ref/sysfuzz/gen/semget.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
