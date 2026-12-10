//! getgid(2), x86-64 syscall 104. Linux: https://man7.org/linux/man-pages/man2/getgid.2.html
//! Stub: returns -ENOSYS. Its parity item is `getgid` (ref/sysfuzz/gen/getgid.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
