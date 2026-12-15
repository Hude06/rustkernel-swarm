//! inotify_init1(2), x86-64 syscall 294. Linux: https://man7.org/linux/man-pages/man2/inotify_init.2.html

use crate::syscall::Args;

pub fn call(args: &Args) -> isize {
    super::inotify_init::inotify_init(args.a0 as u32)
}
