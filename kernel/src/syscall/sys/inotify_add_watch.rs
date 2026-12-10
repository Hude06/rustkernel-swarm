//! inotify_add_watch(2), x86-64 syscall 254. Linux: https://man7.org/linux/man-pages/man2/inotify_add_watch.2.html
//! Stub: returns -ENOSYS. Its parity item is `inotify_add_watch` (ref/sysfuzz/gen/inotify_add_watch.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
