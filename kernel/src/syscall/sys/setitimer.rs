//! setitimer(2), x86-64 syscall 38. Linux: https://man7.org/linux/man-pages/man2/setitimer.2.html
//!
//! No interval timer is ever armed, so the old value is always zeroed and a
//! zeroed request simply succeeds. Which must be 0..=2; anything else is
//! EINVAL. An invalid pointer yields EFAULT.

use crate::syscall::errno::EINVAL;
use crate::syscall::Args;
use crate::uaccess;

pub fn call(args: &Args) -> isize {
    let which = args.a0 as i64;
    if !(0..=2).contains(&which) {
        return -EINVAL;
    }
    let mut it = [0u8; 32];
    let r = uaccess::copy_from_user(it.as_mut_ptr(), args.a1, 32);
    if r != 0 {
        return r; // -EFAULT
    }
    let old = [0u8; 32];
    let r = uaccess::copy_to_user(args.a2, old.as_ptr(), old.len());
    if r != 0 {
        return r; // -EFAULT
    }
    0
}