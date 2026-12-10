//! iopl(2), x86-64 syscall 172. Linux: https://man7.org/linux/man-pages/man2/iopl.2.html
//! Stub: returns -ENOSYS. Its parity item is `iopl` (ref/sysfuzz/gen/iopl.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
