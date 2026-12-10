//! timer_delete(2), x86-64 syscall 226. Linux: https://man7.org/linux/man-pages/man2/timer_delete.2.html
//! Stub: returns -ENOSYS. Its parity item is `timer_delete` (ref/sysfuzz/gen/timer_delete.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
