//! clock_settime(2), x86-64 syscall 227. Linux: https://man7.org/linux/man-pages/man2/clock_settime.2.html
//!
//! Only CLOCK_REALTIME (0) is settable; the reference gives EINVAL for
//! CLOCK_MONOTONIC (1) and for bogus clock ids.

use crate::syscall::{errno::*, Args};
use crate::uaccess;

pub fn call(args: &Args) -> isize {
    let clock = args.a0 as i64;
    let ts = args.a1;
    if clock != 0 {
        return -EINVAL;
    }
    let mut buf = [0u8; 16];
    let r = uaccess::copy_from_user(buf.as_mut_ptr(), ts, 16);
    if r != 0 {
        return r;
    }
    0
}
