//! signalfd4(2), x86-64 syscall 289. Linux: https://man7.org/linux/man-pages/man2/signalfd4.2.html
//!
//! The fd argument must be -1 (AT_FDCWD is not accepted here); anything else
//! is EBADF. sizemask must be 8; other flags than O_CLOEXEC/O_NONBLOCK are
//! EINVAL.

use crate::syscall::errno::{EBADF, EINVAL};
use crate::syscall::sys::ev_common::{make, FD_VALID};
use crate::syscall::Args;

pub fn call(args: &Args) -> isize {
    let fd = args.a0 as i64;
    if args.a2 != 8 {
        return -EINVAL;
    }
    if fd != -1 {
        return -EBADF;
    }
    let flags = args.a3 as u32;
    if flags & !FD_VALID != 0 {
        return -EINVAL;
    }
    make(flags)
}