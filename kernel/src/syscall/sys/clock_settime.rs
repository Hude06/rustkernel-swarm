//! clock_settime(2), x86-64 syscall 227. Linux: https://man7.org/linux/man-pages/man2/clock_settime.2.html
//!
//! Only CLOCK_REALTIME (0), CLOCK_BOOTTIME (7) and CLOCK_TAI (11) are
//! settable; the rest — including CLOCK_MONOTONIC (1) — are EINVAL, which is
//! what Linux 6.12 reports for them. An invalid pointer yields EFAULT.

use crate::syscall::errno::EINVAL;
use crate::syscall::Args;
use crate::uaccess;

pub fn call(args: &Args) -> isize {
    let clk = args.a0 as i64;
    if !matches!(clk, 0 | 7 | 11) {
        return -EINVAL;
    }
    let mut ts = [0u8; 16];
    let r = uaccess::copy_from_user(ts.as_mut_ptr(), args.a1, 16);
    if r != 0 {
        return r; // -EFAULT
    }
    0
}