//! getitimer(2), x86-64 syscall 36. Linux: https://man7.org/linux/man-pages/man2/getitimer.2.html
//!
//! No interval timer is ever armed, so the old value is always zeroed. Which
//! must be ITIMER_REAL/VIRTUAL/PROF (0..=2); anything else is EINVAL.

use crate::syscall::errno::EINVAL;
use crate::syscall::Args;
use crate::uaccess;

pub fn call(args: &Args) -> isize {
    let which = args.a0 as i64;
    if !(0..=2).contains(&which) {
        return -EINVAL;
    }
    let old = [0u8; 32];
    let r = uaccess::copy_to_user(args.a1, old.as_ptr(), old.len());
    if r != 0 {
        return r; // -EFAULT
    }
    0
}