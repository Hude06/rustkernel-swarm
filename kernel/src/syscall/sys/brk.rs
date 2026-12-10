//! brk(2), x86-64 syscall 12. Linux: https://man7.org/linux/man-pages/man2/brk.2.html
//! Stub: returns -ENOSYS. Its parity item is `brk` (ref/sysfuzz/gen/brk.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
