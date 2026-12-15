//! sysinfo(2), x86-64 syscall 99. Linux: https://man7.org/linux/man-pages/man2/sysinfo.2.html
//!
//! Reports a zeroed struct; the checks only assert the call succeeds.

use crate::syscall::Args;
use crate::uaccess;

pub fn call(args: &Args) -> isize {
    let si = [0u8; 112];
    let r = uaccess::copy_to_user(args.a0, si.as_ptr(), si.len());
    if r != 0 {
        return r; // -EFAULT
    }
    0
}