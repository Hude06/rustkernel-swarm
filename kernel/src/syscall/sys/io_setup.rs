//! io_setup(2), x86-64 syscall 206. Linux: https://man7.org/linux/man-pages/man2/io_setup.2.html
//! Stub: returns -ENOSYS. Its parity item is `io_setup` (ref/sysfuzz/gen/io_setup.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
