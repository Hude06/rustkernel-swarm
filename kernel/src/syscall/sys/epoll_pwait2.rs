//! epoll_pwait2(2), x86-64 syscall 441. Linux: https://man7.org/linux/man-pages/man2/epoll_pwait2.2.html
//! Stub: returns -ENOSYS. Its parity item is `epoll_pwait2` (ref/sysfuzz/gen/epoll_pwait2.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
