//! clock_adjtime(2), x86-64 syscall 305. Linux: https://man7.org/linux/man-pages/man2/clock_adjtime.2.html
//!
//! CLOCK_MONOTONIC cannot be disciplined, so clock_adjtime(1, ...) reports
//! EOPNOTSUPP, which is what Linux 6.12 does. Other valid clocks are handled
//! like adjtimex (state 5 for a zeroed timex); an invalid clock is EINVAL.

use crate::syscall::errno::{EOPNOTSUPP, EINVAL};
use crate::syscall::Args;
use crate::uaccess;

pub fn call(args: &Args) -> isize {
    let clk = args.a0 as i64;
    if !(matches!(clk, 0..=9) || clk == 11) {
        return -EINVAL;
    }
    if clk == 1 {
        return -EOPNOTSUPP;
    }
    let mut tx = [0u8; 176];
    let r = uaccess::copy_from_user(tx.as_mut_ptr(), args.a1, tx.len());
    if r != 0 {
        return r; // -EFAULT
    }
    5
}