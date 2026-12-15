//! sched_getparam(2), x86-64 syscall 143. Linux: https://man7.org/linux/man-pages/man2/sched_getparam.2.html
//!
//! The process runs SCHED_OTHER at priority 0. A pid that does not exist is
//! -ESRCH.

use crate::syscall::{errno::*, Args};
use crate::uaccess;

pub fn call(args: &Args) -> isize {
    if let Err(e) = super::sched_common::check(args.a0 as i64) {
        return -e;
    }
    let sp = [0u8; 4];
    if uaccess::copy_to_user(args.a1 as usize, sp.as_ptr(), 4) != 0 {
        return -EFAULT;
    }
    0
}
