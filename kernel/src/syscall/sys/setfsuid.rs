//! setfsuid(2), x86-64 syscall 122. Linux: https://man7.org/linux/man-pages/man2/setfsuid.2.html
//! Stub: returns -ENOSYS. Its parity item is `setfsuid` (ref/sysfuzz/gen/setfsuid.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
