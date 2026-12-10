//! rt_sigpending(2), x86-64 syscall 127. Linux: https://man7.org/linux/man-pages/man2/rt_sigpending.2.html
//! Stub: returns -ENOSYS. Its parity item is `rt_sigpending` (ref/sysfuzz/gen/rt_sigpending.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
