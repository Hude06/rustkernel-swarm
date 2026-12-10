//! lseek(2), x86-64 syscall 8. Linux: https://man7.org/linux/man-pages/man2/lseek.2.html
//! Stub: returns -ENOSYS. Its parity item is `lseek` (ref/sysfuzz/gen/lseek.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
