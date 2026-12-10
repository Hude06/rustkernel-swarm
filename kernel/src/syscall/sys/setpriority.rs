//! setpriority(2), x86-64 syscall 141. Linux: https://man7.org/linux/man-pages/man2/setpriority.2.html
//! Stub: returns -ENOSYS. Its parity item is `setpriority` (ref/sysfuzz/gen/setpriority.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
