//! setregid(2), x86-64 syscall 114. Linux: https://man7.org/linux/man-pages/man2/setregid.2.html
//! Stub: returns -ENOSYS. Its parity item is `setregid` (ref/sysfuzz/gen/setregid.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
