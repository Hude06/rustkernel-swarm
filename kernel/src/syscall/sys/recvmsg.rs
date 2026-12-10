//! recvmsg(2), x86-64 syscall 47. Linux: https://man7.org/linux/man-pages/man2/recvmsg.2.html
//! Stub: returns -ENOSYS. Its parity item is `recvmsg` (ref/sysfuzz/gen/recvmsg.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
