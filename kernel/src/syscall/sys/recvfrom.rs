//! recvfrom(2), x86-64 syscall 45. Linux: https://man7.org/linux/man-pages/man2/recvfrom.2.html
//! Stub: returns -ENOSYS. Its parity item is `recvfrom` (ref/sysfuzz/gen/recvfrom.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
