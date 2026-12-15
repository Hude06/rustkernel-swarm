//! sched_setparam(2), x86-64 syscall 142. Linux: https://man7.org/linux/man-pages/man2/sched_setparam.2.html
//!
//! SCHED_OTHER takes any priority, so this always succeeds for the calling
//! process. A pid that does not exist is -ESRCH.

use crate::syscall::{errno::*, Args};
use crate::uaccess;

pub fn call(args: &Args) -> isize {
    if let Err(e) = super::sched_common::check(args.a0 as i64) {
        return -e;
    }
    let mut sp = [0u8; 4];
    if uaccess::copy_from_user(sp.as_mut_ptr(), args.a1 as usize, 4) != 0 {
        return -EFAULT;
    }
    0
}
