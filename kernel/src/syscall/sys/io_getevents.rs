//! io_getevents(2), x86-64 syscall 208. Linux: https://man7.org/linux/man-pages/man2/io_getevents.2.html
//! Stub: returns -ENOSYS. Its parity item is `io_getevents` (ref/sysfuzz/gen/io_getevents.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
