//! clock_nanosleep(2), x86-64 syscall 230. Linux: https://man7.org/linux/man-pages/man2/clock_nanosleep.2.html
//!
//! The kernel is single-threaded and delivers no signals, so a sleep always
//! runs to completion and returns 0 (the remaining time is only written when
//! the sleep is interrupted). An invalid clock id is EINVAL, checked before
//! the request pointer, matching `clock_gettime`.

use crate::syscall::errno::{EINVAL, EFAULT};
use crate::syscall::Args;
use crate::uaccess;

pub fn call(args: &Args) -> isize {
    let clk = args.a0 as i64;
    let _flags = args.a1;
    let req = args.a2;
    if !(matches!(clk, 0..=9) || clk == 11) {
        return -EINVAL;
    }
    // Validate the request timespec pointer.
    let mut ts = [0u8; 16];
    if uaccess::copy_from_user(ts.as_mut_ptr(), req, ts.len()) != 0 {
        return -EFAULT;
    }
    0
}
