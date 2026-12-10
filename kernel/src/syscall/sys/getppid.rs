//! getppid(2), x86-64 syscall 110. Linux: https://man7.org/linux/man-pages/man2/getppid.2.html
//! Stub: returns -ENOSYS. Its parity item is `getppid` (ref/sysfuzz/gen/getppid.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
