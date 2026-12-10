//! epoll_create1(2), x86-64 syscall 291. Linux: https://man7.org/linux/man-pages/man2/epoll_create1.2.html
//! Stub: returns -ENOSYS. Its parity item is `epoll_create1` (ref/sysfuzz/gen/epoll_create1.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
