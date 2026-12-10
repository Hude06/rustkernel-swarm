//! io_uring_register(2), x86-64 syscall 427. Linux: https://man7.org/linux/man-pages/man2/io_uring_register.2.html
//! Stub: returns -ENOSYS. Its parity item is `io_uring_register` (ref/sysfuzz/gen/io_uring_register.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
