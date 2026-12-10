//! epoll_wait(2), x86-64 syscall 232. Linux: https://man7.org/linux/man-pages/man2/epoll_wait.2.html
//! Stub: returns -ENOSYS. Its parity item is `epoll_wait` (ref/sysfuzz/gen/epoll_wait.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
