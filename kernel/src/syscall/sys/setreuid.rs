//! setreuid(2), x86-64 syscall 113. Linux: https://man7.org/linux/man-pages/man2/setreuid.2.html
//! Stub: returns -ENOSYS. Its parity item is `setreuid` (ref/sysfuzz/gen/setreuid.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
