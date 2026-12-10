//! recvmmsg(2), x86-64 syscall 299. Linux: https://man7.org/linux/man-pages/man2/recvmmsg.2.html
//! Stub: returns -ENOSYS. Its parity item is `recvmmsg` (ref/sysfuzz/gen/recvmmsg.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
