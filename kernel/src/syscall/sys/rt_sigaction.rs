//! rt_sigaction(2), x86-64 syscall 13. Linux: https://man7.org/linux/man-pages/man2/rt_sigaction.2.html
//! Stub: returns -ENOSYS. Its parity item is `rt_sigaction` (ref/sysfuzz/gen/rt_sigaction.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
