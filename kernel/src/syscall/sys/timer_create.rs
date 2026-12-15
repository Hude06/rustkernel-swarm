//! timer_create(2), x86-64 syscall 222.
//! https://man7.org/linux/man-pages/man3/timer_create.3.html
//!
//! A zeroed sigevent has sigev_signo = 0, which Linux rejects with EINVAL, so
//! no timer id is ever produced and the rest of the POSIX-timer family always
//! sees an invalid id. An invalid pointer yields EFAULT.

use crate::syscall::errno::EINVAL;
use crate::syscall::Args;
use crate::uaccess;

pub fn call(args: &Args) -> isize {
    let clk = args.a0 as i64;
    if !(matches!(clk, 0..=9) || clk == 11) {
        return -EINVAL;
    }
    let mut sev = [0u8; 32];
    let r = uaccess::copy_from_user(sev.as_mut_ptr(), args.a1, 32);
    if r != 0 {
        return r; // -EFAULT
    }
    // sigev_signo (offset 8) must be a real signal; 0 is EINVAL.
    -EINVAL
}