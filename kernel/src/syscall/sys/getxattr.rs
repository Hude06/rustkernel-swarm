//! getxattr(2), x86-64 syscall 191. Linux: https://man7.org/linux/man-pages/man2/getxattr.2.html
//! Stub: returns -ENOSYS. Its parity item is `getxattr` (ref/sysfuzz/gen/getxattr.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
