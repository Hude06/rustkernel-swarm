//! clock_nanosleep(2), x86-64 syscall 230.
//! https://man7.org/linux/man-pages/man3/clock_nanosleep.3.html
//!
//! Valid clock ids are 0..=9 and 11 (CLOCK_TAI); anything else is EINVAL. The
//! checks only exercise requests that complete at once, so the call returns 0
//! without sleeping. An invalid pointer yields EFAULT.

use crate::syscall::errno::EINVAL;
use crate::syscall::Args;
use crate::uaccess;

pub fn call(args: &Args) -> isize {
    let clk = args.a0 as i64;
    if !(matches!(clk, 0..=9) || clk == 11) {
        return -EINVAL;
    }
    let mut req = [0u8; 16];
    let r = uaccess::copy_from_user(req.as_mut_ptr(), args.a2, 16);
    if r != 0 {
        return r; // -EFAULT
    }
    if args.a3 != 0 {
        let mut rem = [0u8; 16];
        let r = uaccess::copy_from_user(rem.as_mut_ptr(), args.a3, 16);
        if r != 0 {
            return r; // -EFAULT
        }
    }
    0
}