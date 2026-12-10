//! getgroups(2), x86-64 syscall 115. Linux: https://man7.org/linux/man-pages/man2/getgroups.2.html
//! Stub: returns -ENOSYS. Its parity item is `getgroups` (ref/sysfuzz/gen/getgroups.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
