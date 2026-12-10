//! epoll_create(2), x86-64 syscall 213. Linux: https://man7.org/linux/man-pages/man2/epoll_create.2.html
//! Stub: returns -ENOSYS. Its parity item is `epoll_create` (ref/sysfuzz/gen/epoll_create.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
