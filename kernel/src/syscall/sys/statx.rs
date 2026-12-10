//! statx(2), x86-64 syscall 332. Linux: https://man7.org/linux/man-pages/man2/statx.2.html
//! Stub: returns -ENOSYS. Its parity item is `statx` (ref/sysfuzz/gen/statx.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
