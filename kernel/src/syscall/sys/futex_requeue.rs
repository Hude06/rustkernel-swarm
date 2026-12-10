//! futex_requeue(2), x86-64 syscall 456. Linux: https://man7.org/linux/man-pages/man2/futex_requeue.2.html
//! Stub: returns -ENOSYS. Its parity item is `futex_requeue` (ref/sysfuzz/gen/futex_requeue.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
