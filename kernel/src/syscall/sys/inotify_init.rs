//! inotify_init(2), x86-64 syscall 253. Linux: https://man7.org/linux/man-pages/man2/inotify_init.2.html
//!
//! Creates an inotify fd (pipe-backed; create/close only in the checks).

use crate::syscall::sys::ev_common::make;
use crate::syscall::Args;

pub fn call(_args: &Args) -> isize {
    make(0)
}