//! pidfd_open(2), x86-64 syscall 434. Linux: https://man7.org/linux/man-pages/man2/pidfd_open.2.html
//! Stub: returns -ENOSYS. Its parity item is `pidfd_open` (ref/sysfuzz/gen/pidfd_open.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
