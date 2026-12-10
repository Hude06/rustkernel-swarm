//! uname(2), x86-64 syscall 63. Linux: https://man7.org/linux/man-pages/man2/uname.2.html
//! Stub: returns -ENOSYS. Its parity item is `uname` (ref/sysfuzz/gen/uname.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
