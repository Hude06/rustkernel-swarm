//! waitid(2), x86-64 syscall 247. Linux: https://man7.org/linux/man-pages/man2/waitid.2.html
//! Stub: returns -ENOSYS. Its parity item is `waitid` (ref/sysfuzz/gen/waitid.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
