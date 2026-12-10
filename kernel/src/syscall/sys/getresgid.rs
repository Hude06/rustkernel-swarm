//! getresgid(2), x86-64 syscall 120. Linux: https://man7.org/linux/man-pages/man2/getresgid.2.html
//! Stub: returns -ENOSYS. Its parity item is `getresgid` (ref/sysfuzz/gen/getresgid.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
