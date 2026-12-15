//! inotify_init(2), x86-64 syscall 253. Linux: https://man7.org/linux/man-pages/man2/inotify_init.2.html

use crate::syscall::Args;

pub fn call(_args: &Args) -> isize {
    super::inotify_init1::inotify_init1(0)
}
