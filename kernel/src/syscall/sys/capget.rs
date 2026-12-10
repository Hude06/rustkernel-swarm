//! capget(2), x86-64 syscall 125. Linux: https://man7.org/linux/man-pages/man2/capget.2.html
//! Stub: returns -ENOSYS. Its parity item is `capget` (ref/sysfuzz/gen/capget.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
