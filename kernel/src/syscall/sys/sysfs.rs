//! sysfs(2), x86-64 syscall 139. Linux: https://man7.org/linux/man-pages/man2/sysfs.2.html
//! Stub: returns -ENOSYS. Its parity item is `sysfs` (ref/sysfuzz/gen/sysfs.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
