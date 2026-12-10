//! listxattr(2), x86-64 syscall 194. Linux: https://man7.org/linux/man-pages/man2/listxattr.2.html
//! Stub: returns -ENOSYS. Its parity item is `listxattr` (ref/sysfuzz/gen/listxattr.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
