//! inotify_init1(2), x86-64 syscall 294. Linux: https://man7.org/linux/man-pages/man2/inotify_init1.2.html
//! Stub: returns -ENOSYS. Its parity item is `inotify_init1` (ref/sysfuzz/gen/inotify_init1.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
