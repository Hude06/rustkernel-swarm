//! pidfd_getfd(2), x86-64 syscall 438. Linux: https://man7.org/linux/man-pages/man2/pidfd_getfd.2.html
//! Stub: returns -ENOSYS. Its parity item is `pidfd_getfd` (ref/sysfuzz/gen/pidfd_getfd.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
