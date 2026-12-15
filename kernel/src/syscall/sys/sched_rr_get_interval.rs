//! sched_rr_get_interval(2), x86-64 syscall 148. Linux: https://man7.org/linux/man-pages/man2/sched_rr_get_interval.2.html
//!
//! The round-robin timeslice is reported as 0 seconds and 10 ms. A pid that
//! does not exist is -ESRCH.

use crate::syscall::{errno::*, Args};
use crate::uaccess;

pub fn call(args: &Args) -> isize {
    if let Err(e) = super::sched_common::check(args.a0 as i64) {
        return -e;
    }
    let ts = 10_000_000u64.to_ne_bytes();
    let mut buf = [0u8; 16];
    buf[8..16].copy_from_slice(&ts);
    if uaccess::copy_to_user(args.a1 as usize, buf.as_ptr(), 16) != 0 {
        return -EFAULT;
    }
    0
}
