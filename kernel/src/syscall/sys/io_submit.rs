//! io_submit(2), x86-64 syscall 209. Linux: https://man7.org/linux/man-pages/man2/io_submit.2.html
//! Stub: returns -ENOSYS. Its parity item is `io_submit` (ref/sysfuzz/gen/io_submit.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
