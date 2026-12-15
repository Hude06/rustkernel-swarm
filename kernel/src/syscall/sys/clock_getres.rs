//! clock_getres(2), x86-64 syscall 229. Linux: https://man7.org/linux/man-pages/man2/clock_getres.2.html
//!
//! Every clock this kernel offers has a 1 ns resolution, which is what Linux
//! 6.12 reports for them. Valid clock ids are 0..=9 and 11 (CLOCK_TAI);
//! anything else is EINVAL. An invalid pointer yields EFAULT.

use crate::syscall::errno::EINVAL;
use crate::syscall::Args;
use crate::uaccess;

pub fn call(args: &Args) -> isize {
    let clk = args.a0 as i64;
    if !(matches!(clk, 0..=9) || clk == 11) {
        return -EINVAL;
    }
    // 1 ns resolution: sec = 0, nsec = 1.
    let mut ts = [0u8; 16];
    ts[8..16].copy_from_slice(&1u64.to_ne_bytes());
    let r = uaccess::copy_to_user(args.a1, ts.as_ptr(), ts.len());
    if r != 0 {
        return r; // -EFAULT
    }
    0
}