//! clock_getres(2), x86-64 syscall 229. Linux: https://man7.org/linux/man-pages/man2/clock_getres.2.html
//!
//! Reports the resolution of a clock. The monotonic/realtime sources here are
//! counter-derived, so the resolution is reported as 1ns. An invalid clock id
//! is EINVAL, matching `clock_gettime`.

use crate::syscall::errno::{EINVAL, EFAULT};
use crate::syscall::Args;
use crate::uaccess;

pub fn call(args: &Args) -> isize {
    let clk = args.a0 as i64;
    let res = args.a1;
    if !(matches!(clk, 0..=9) || clk == 11) {
        return -EINVAL;
    }
    // 1ns resolution: sec=0, nsec=1.
    let mut buf = [0u8; 16];
    buf[8..16].copy_from_slice(&1u64.to_ne_bytes());
    if res != 0 {
        if uaccess::copy_to_user(res, buf.as_ptr(), buf.len()) != 0 {
            return -EFAULT;
        }
    }
    0
}
