//! syncfs(2), x86-64 syscall 306. Linux: https://man7.org/linux/man-pages/man2/syncfs.2.html
//! Stub: returns -ENOSYS. Its parity item is `syncfs` (ref/sysfuzz/gen/syncfs.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
