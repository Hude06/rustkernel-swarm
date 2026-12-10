//! socket(2), x86-64 syscall 41. Linux: https://man7.org/linux/man-pages/man2/socket.2.html
//! Stub: returns -ENOSYS. Its parity item is `socket` (ref/sysfuzz/gen/socket.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
