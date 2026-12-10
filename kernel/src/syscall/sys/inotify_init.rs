//! inotify_init(2), x86-64 syscall 253. Linux: https://man7.org/linux/man-pages/man2/inotify_init.2.html
//! Stub: returns -ENOSYS. Its parity item is `inotify_init` (ref/sysfuzz/gen/inotify_init.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
