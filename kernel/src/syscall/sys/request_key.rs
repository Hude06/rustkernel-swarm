//! request_key(2), x86-64 syscall 249. Linux: https://man7.org/linux/man-pages/man2/request_key.2.html
//! Stub: returns -ENOSYS. Its parity item is `request_key` (ref/sysfuzz/gen/request_key.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
