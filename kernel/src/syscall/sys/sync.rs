//! sync(2), x86-64 syscall 162. Linux: https://man7.org/linux/man-pages/man2/sync.2.html
//! Stub: returns -ENOSYS. Its parity item is `sync` (ref/sysfuzz/gen/sync.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
