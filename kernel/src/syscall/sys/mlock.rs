//! mlock(2), x86-64 syscall 149. Linux: https://man7.org/linux/man-pages/man2/mlock.2.html
//! Stub: returns -ENOSYS. Its parity item is `mlock` (ref/sysfuzz/gen/mlock.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
