//! inotify_init1(2), x86-64 syscall 294. Linux: https://man7.org/linux/man-pages/man2/inotify_init1.2.html
//!
//! O_CLOEXEC/O_NONBLOCK flags; anything else is EINVAL. The fd is pipe-backed
//! (create/close only in the checks).

use crate::syscall::errno::EINVAL;
use crate::syscall::sys::ev_common::{make, FD_VALID};
use crate::syscall::Args;

pub fn call(args: &Args) -> isize {
    let flags = args.a0 as u32;
    if flags & !FD_VALID != 0 {
        return -EINVAL;
    }
    make(flags)
}