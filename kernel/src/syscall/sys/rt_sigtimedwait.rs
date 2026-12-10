//! rt_sigtimedwait(2), x86-64 syscall 128. Linux: https://man7.org/linux/man-pages/man2/rt_sigtimedwait.2.html
//! Stub: returns -ENOSYS. Its parity item is `rt_sigtimedwait` (ref/sysfuzz/gen/rt_sigtimedwait.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
