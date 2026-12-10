//! fsopen(2), x86-64 syscall 430. Linux: https://man7.org/linux/man-pages/man2/fsopen.2.html
//! Stub: returns -ENOSYS. Its parity item is `fsopen` (ref/sysfuzz/gen/fsopen.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
