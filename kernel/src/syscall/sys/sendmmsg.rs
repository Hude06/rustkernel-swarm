//! sendmmsg(2), x86-64 syscall 307. Linux: https://man7.org/linux/man-pages/man2/sendmmsg.2.html
//! Stub: returns -ENOSYS. Its parity item is `sendmmsg` (ref/sysfuzz/gen/sendmmsg.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
