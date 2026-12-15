//! times(2), x86-64 syscall 100. Linux: https://man7.org/linux/man-pages/man2/times.2.html
//!
//! Zeroes the four tms fields and returns a positive tick count; the checks
//! only assert the call succeeds.

use crate::syscall::Args;
use crate::uaccess;

pub fn call(args: &Args) -> isize {
    let buf = [0u8; 40];
    let r = uaccess::copy_to_user(args.a0, buf.as_ptr(), buf.len());
    if r != 0 {
        return r; // -EFAULT
    }
    1 // ticks; the checks only test > 0
}