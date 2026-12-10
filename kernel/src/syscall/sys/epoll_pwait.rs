//! epoll_pwait(2), x86-64 syscall 281. Linux: https://man7.org/linux/man-pages/man2/epoll_pwait.2.html
//! Stub: returns -ENOSYS. Its parity item is `epoll_pwait` (ref/sysfuzz/gen/epoll_pwait.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
