//! setresuid(2), x86-64 syscall 117. Linux: https://man7.org/linux/man-pages/man2/setresuid.2.html
//! Stub: returns -ENOSYS. Its parity item is `setresuid` (ref/sysfuzz/gen/setresuid.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
