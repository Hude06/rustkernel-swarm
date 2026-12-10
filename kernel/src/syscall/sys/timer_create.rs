//! timer_create(2), x86-64 syscall 222. Linux: https://man7.org/linux/man-pages/man2/timer_create.2.html
//! Stub: returns -ENOSYS. Its parity item is `timer_create` (ref/sysfuzz/gen/timer_create.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
