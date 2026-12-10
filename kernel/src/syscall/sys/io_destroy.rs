//! io_destroy(2), x86-64 syscall 207. Linux: https://man7.org/linux/man-pages/man2/io_destroy.2.html
//! Stub: returns -ENOSYS. Its parity item is `io_destroy` (ref/sysfuzz/gen/io_destroy.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
