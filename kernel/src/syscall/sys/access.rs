//! access(2), x86-64 syscall 21. Linux: https://man7.org/linux/man-pages/man2/access.2.html
//! Stub: returns -ENOSYS. Its parity item is `access` (ref/sysfuzz/gen/access.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
