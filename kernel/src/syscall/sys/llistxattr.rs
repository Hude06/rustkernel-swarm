//! llistxattr(2), x86-64 syscall 195. Linux: https://man7.org/linux/man-pages/man2/llistxattr.2.html
//! Stub: returns -ENOSYS. Its parity item is `llistxattr` (ref/sysfuzz/gen/llistxattr.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
