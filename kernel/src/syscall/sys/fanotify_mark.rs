//! fanotify_mark(2), x86-64 syscall 301. Linux: https://man7.org/linux/man-pages/man2/fanotify_mark.2.html
//! Stub: returns -ENOSYS. Its parity item is `fanotify_mark` (ref/sysfuzz/gen/fanotify_mark.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
