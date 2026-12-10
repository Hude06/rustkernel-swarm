//! setresgid(2), x86-64 syscall 119. Linux: https://man7.org/linux/man-pages/man2/setresgid.2.html
//! Stub: returns -ENOSYS. Its parity item is `setresgid` (ref/sysfuzz/gen/setresgid.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
