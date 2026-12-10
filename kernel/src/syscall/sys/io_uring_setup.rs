//! io_uring_setup(2), x86-64 syscall 425. Linux: https://man7.org/linux/man-pages/man2/io_uring_setup.2.html
//! Stub: returns -ENOSYS. Its parity item is `io_uring_setup` (ref/sysfuzz/gen/io_uring_setup.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
