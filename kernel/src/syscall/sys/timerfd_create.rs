//! timerfd_create(2), x86-64 syscall 283. Linux: https://man7.org/linux/man-pages/man2/timerfd_create.2.html
//! Stub: returns -ENOSYS. Its parity item is `timerfd_create` (ref/sysfuzz/gen/timerfd_create.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
