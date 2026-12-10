//! alarm(2), x86-64 syscall 37. Linux: https://man7.org/linux/man-pages/man2/alarm.2.html
//! Stub: returns -ENOSYS. Its parity item is `alarm` (ref/sysfuzz/gen/alarm.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
