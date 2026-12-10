//! fgetxattr(2), x86-64 syscall 193. Linux: https://man7.org/linux/man-pages/man2/fgetxattr.2.html
//! Stub: returns -ENOSYS. Its parity item is `fgetxattr` (ref/sysfuzz/gen/fgetxattr.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
