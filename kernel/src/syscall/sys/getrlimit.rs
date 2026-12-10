//! getrlimit(2), x86-64 syscall 97. Linux: https://man7.org/linux/man-pages/man2/getrlimit.2.html
//! Stub: returns -ENOSYS. Its parity item is `getrlimit` (ref/sysfuzz/gen/getrlimit.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
