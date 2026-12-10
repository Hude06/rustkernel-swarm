//! epoll_wait_old(2), x86-64 syscall 215. Linux: https://man7.org/linux/man-pages/man2/epoll_wait_old.2.html
//! Linux has no entry point for this number (not implemented there either).
//! Stub: returns -ENOSYS. Its parity item is `epoll_wait_old` (ref/sysfuzz/gen/epoll_wait_old.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
