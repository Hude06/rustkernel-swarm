//! shmat(2), x86-64 syscall 30. Linux: https://man7.org/linux/man-pages/man2/shmat.2.html
//! Stub: returns -ENOSYS. Its parity item is `shmat` (ref/sysfuzz/gen/shmat.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
