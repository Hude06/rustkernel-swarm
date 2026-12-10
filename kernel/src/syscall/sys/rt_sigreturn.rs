//! rt_sigreturn(2), x86-64 syscall 15. Linux: https://man7.org/linux/man-pages/man2/rt_sigreturn.2.html
//! Stub: returns -ENOSYS. Its parity item is `rt_sigreturn` (ref/sysfuzz/gen/rt_sigreturn.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
