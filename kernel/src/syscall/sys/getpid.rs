//! getpid(2), x86-64 syscall 39. Linux: https://man7.org/linux/man-pages/man2/getpid.2.html
//! Stub: returns -ENOSYS. Its parity item is `getpid` (ref/sysfuzz/gen/getpid.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
