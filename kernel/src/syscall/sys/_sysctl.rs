//! _sysctl(2), x86-64 syscall 156. Linux: https://man7.org/linux/man-pages/man2/_sysctl.2.html
//! Stub: returns -ENOSYS. Its parity item is `_sysctl` (ref/sysfuzz/gen/_sysctl.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
