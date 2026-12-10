//! lsetxattr(2), x86-64 syscall 189. Linux: https://man7.org/linux/man-pages/man2/lsetxattr.2.html
//! Stub: returns -ENOSYS. Its parity item is `lsetxattr` (ref/sysfuzz/gen/lsetxattr.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
