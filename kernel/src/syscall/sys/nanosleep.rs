//! nanosleep(2), x86-64 syscall 35. Linux: https://man7.org/linux/man-pages/man2/nanosleep.2.html
//!
//! The kernel is single-threaded and delivers no signals, so a sleep always
//! runs to completion: the call returns 0 and leaves `rem` untouched (Linux
//! only writes the remaining time when the sleep is interrupted). A bad
//! request pointer yields EFAULT, as Linux reports.

use crate::syscall::errno::EFAULT;
use crate::syscall::Args;
use crate::uaccess;

pub fn call(args: &Args) -> isize {
    let req = args.a0;
    // Validate the timespec pointer (16 bytes: tv_sec, tv_nsec).
    let mut ts = [0u8; 16];
    if uaccess::copy_from_user(ts.as_mut_ptr(), req, ts.len()) != 0 {
        return -EFAULT;
    }
    0
}
