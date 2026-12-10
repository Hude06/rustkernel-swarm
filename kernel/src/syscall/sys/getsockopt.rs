//! getsockopt(2), x86-64 syscall 55. Linux: https://man7.org/linux/man-pages/man2/getsockopt.2.html
//! Stub: returns -ENOSYS. Its parity item is `getsockopt` (ref/sysfuzz/gen/getsockopt.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
