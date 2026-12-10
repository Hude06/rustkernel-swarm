//! mlock2(2), x86-64 syscall 325. Linux: https://man7.org/linux/man-pages/man2/mlock2.2.html
//! Stub: returns -ENOSYS. Its parity item is `mlock2` (ref/sysfuzz/gen/mlock2.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
