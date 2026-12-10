//! creat(2), x86-64 syscall 85. Linux: https://man7.org/linux/man-pages/man2/creat.2.html
//! Stub: returns -ENOSYS. Its parity item is `creat` (ref/sysfuzz/gen/creat.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
