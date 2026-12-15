//! signalfd(2), x86-64 syscall 282. Linux: https://man7.org/linux/man-pages/man2/signalfd.2.html
//!
//! Like signalfd4 without flags: fd must be -1 (EBADF otherwise), sizemask 8.

use crate::syscall::errno::{EBADF, EINVAL};
use crate::syscall::sys::ev_common::make;
use crate::syscall::Args;

pub fn call(args: &Args) -> isize {
    let fd = args.a0 as i64;
    if fd != -1 {
        return -EBADF;
    }
    if args.a2 != 8 {
        return -EINVAL;
    }
    make(0)
}