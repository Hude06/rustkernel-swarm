//! add_key(2), x86-64 syscall 248. Linux: https://man7.org/linux/man-pages/man2/add_key.2.html
//! Stub: returns -ENOSYS. Its parity item is `add_key` (ref/sysfuzz/gen/add_key.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
