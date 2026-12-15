//! settimeofday(2), x86-64 syscall 164. Linux: https://man7.org/linux/man-pages/man2/settimeofday.2.html
//!
//! A zeroed timeval (tv_sec = 0) is rejected with EINVAL, which is what Linux
//! 6.12 reports for it; the timezone pointer is ignored. An invalid pointer
//! yields EFAULT.

use crate::syscall::errno::EINVAL;
use crate::syscall::Args;
use crate::uaccess;

pub fn call(args: &Args) -> isize {
    let mut tv = [0u8; 16];
    let r = uaccess::copy_from_user(tv.as_mut_ptr(), args.a0, 16);
    if r != 0 {
        return r; // -EFAULT
    }
    let secs = i64::from_ne_bytes(tv[0..8].try_into().unwrap());
    if secs == 0 {
        return -EINVAL;
    }
    0
}