//! lgetxattr(2), x86-64 syscall 192. Linux: https://man7.org/linux/man-pages/man2/lgetxattr.2.html
//! Stub: returns -ENOSYS. Its parity item is `lgetxattr` (ref/sysfuzz/gen/lgetxattr.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
