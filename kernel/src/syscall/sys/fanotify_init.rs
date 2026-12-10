//! fanotify_init(2), x86-64 syscall 300. Linux: https://man7.org/linux/man-pages/man2/fanotify_init.2.html
//! Stub: returns -ENOSYS. Its parity item is `fanotify_init` (ref/sysfuzz/gen/fanotify_init.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
