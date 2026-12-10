//! setgroups(2), x86-64 syscall 116. Linux: https://man7.org/linux/man-pages/man2/setgroups.2.html
//! Stub: returns -ENOSYS. Its parity item is `setgroups` (ref/sysfuzz/gen/setgroups.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
