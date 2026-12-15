//! eventfd(2), x86-64 syscall 284. Linux: https://man7.org/linux/man-pages/man2/eventfd.2.html
//!
//! Like eventfd2 but the flags are O_CLOEXEC/O_NONBLOCK; anything else is
//! EINVAL.

use crate::syscall::errno::EINVAL;
use crate::syscall::sys::ev_common::{make, FD_VALID};
use crate::syscall::Args;

pub fn call(args: &Args) -> isize {
    let flags = args.a1 as u32;
    if flags & !FD_VALID != 0 {
        return -EINVAL;
    }
    make(flags)
}