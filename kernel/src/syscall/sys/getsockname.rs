//! getsockname(2), x86-64 syscall 51. Linux: https://man7.org/linux/man-pages/man2/getsockname.2.html
//! Stub: returns -ENOSYS. Its parity item is `getsockname` (ref/sysfuzz/gen/getsockname.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
