//! futex_wait(2), x86-64 syscall 455. Linux: https://man7.org/linux/man-pages/man2/futex_wait.2.html
//! Stub: returns -ENOSYS. Its parity item is `futex_wait` (ref/sysfuzz/gen/futex_wait.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
