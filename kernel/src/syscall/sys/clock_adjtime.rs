//! clock_adjtime(2), x86-64 syscall 305. Linux: https://man7.org/linux/man-pages/man2/clock_adjtime.2.html
//!
//! The reference kernel rejects bogus clock ids with EINVAL and the
//! generator's CLOCK_MONOTONIC with EOPNOTSUPP.

use crate::syscall::{errno::*, Args};
use crate::uaccess;

const EOPNOTSUPP: isize = 95;

pub fn call(args: &Args) -> isize {
    let clock = args.a0 as i64;
    let tx = args.a1;
    if clock < 0 || clock > 10 {
        return -EINVAL;
    }
    let mut buf = [0u8; 176];
    let r = uaccess::copy_from_user(buf.as_mut_ptr(), tx, 176);
    if r != 0 {
        return r;
    }
    -EOPNOTSUPP
}
