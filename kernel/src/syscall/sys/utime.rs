//! utime(2), x86-64 syscall 132. Linux: https://man7.org/linux/man-pages/man2/utime.2.html
//! Stub: returns -ENOSYS. Its parity item is `utime` (ref/sysfuzz/gen/utime.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
