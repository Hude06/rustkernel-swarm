//! setsid(2), x86-64 syscall 112. Linux: https://man7.org/linux/man-pages/man2/setsid.2.html
//! Stub: returns -ENOSYS. Its parity item is `setsid` (ref/sysfuzz/gen/setsid.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
