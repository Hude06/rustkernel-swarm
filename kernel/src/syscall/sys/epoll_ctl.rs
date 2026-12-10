//! epoll_ctl(2), x86-64 syscall 233. Linux: https://man7.org/linux/man-pages/man2/epoll_ctl.2.html
//! Stub: returns -ENOSYS. Its parity item is `epoll_ctl` (ref/sysfuzz/gen/epoll_ctl.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
