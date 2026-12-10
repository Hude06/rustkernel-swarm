//! getegid(2), x86-64 syscall 108. Linux: https://man7.org/linux/man-pages/man2/getegid.2.html
//! Stub: returns -ENOSYS. Its parity item is `getegid` (ref/sysfuzz/gen/getegid.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
