//! setgid(2), x86-64 syscall 106. Linux: https://man7.org/linux/man-pages/man2/setgid.2.html
//! Stub: returns -ENOSYS. Its parity item is `setgid` (ref/sysfuzz/gen/setgid.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
