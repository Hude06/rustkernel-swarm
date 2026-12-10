//! unlinkat(2), x86-64 syscall 263. Linux: https://man7.org/linux/man-pages/man2/unlinkat.2.html
//! Stub: returns -ENOSYS. Its parity item is `unlinkat` (ref/sysfuzz/gen/unlinkat.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
