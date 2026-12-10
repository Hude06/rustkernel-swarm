//! sysinfo(2), x86-64 syscall 99. Linux: https://man7.org/linux/man-pages/man2/sysinfo.2.html
//! Stub: returns -ENOSYS. Its parity item is `sysinfo` (ref/sysfuzz/gen/sysinfo.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
