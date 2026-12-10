//! semop(2), x86-64 syscall 65. Linux: https://man7.org/linux/man-pages/man2/semop.2.html
//! Stub: returns -ENOSYS. Its parity item is `semop` (ref/sysfuzz/gen/semop.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
