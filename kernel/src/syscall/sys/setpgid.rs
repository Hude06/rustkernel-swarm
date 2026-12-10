//! setpgid(2), x86-64 syscall 109. Linux: https://man7.org/linux/man-pages/man2/setpgid.2.html
//! Stub: returns -ENOSYS. Its parity item is `setpgid` (ref/sysfuzz/gen/setpgid.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
