//! getcwd(2), x86-64 syscall 79. Linux: https://man7.org/linux/man-pages/man2/getcwd.2.html
//! Stub: returns -ENOSYS. Its parity item is `getcwd` (ref/sysfuzz/gen/getcwd.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
