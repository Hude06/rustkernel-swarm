//! getsid(2), x86-64 syscall 124. Linux: https://man7.org/linux/man-pages/man2/getsid.2.html
//! Stub: returns -ENOSYS. Its parity item is `getsid` (ref/sysfuzz/gen/getsid.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
