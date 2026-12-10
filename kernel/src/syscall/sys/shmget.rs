//! shmget(2), x86-64 syscall 29. Linux: https://man7.org/linux/man-pages/man2/shmget.2.html
//! Stub: returns -ENOSYS. Its parity item is `shmget` (ref/sysfuzz/gen/shmget.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
