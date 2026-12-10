//! futex_waitv(2), x86-64 syscall 449. Linux: https://man7.org/linux/man-pages/man2/futex_waitv.2.html
//! Stub: returns -ENOSYS. Its parity item is `futex_waitv` (ref/sysfuzz/gen/futex_waitv.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
