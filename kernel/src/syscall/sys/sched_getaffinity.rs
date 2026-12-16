//! sched_getaffinity(2), x86-64 syscall 204. Linux: https://man7.org/linux/man-pages/man2/sched_getaffinity.2.html
//!
//! The machine has one CPU, so the affinity mask is bit 0 set and the call
//! reports 8 bytes. A size too small for the kernel mask is -EINVAL.

use crate::syscall::{errno::*, proc, Args};
use crate::uaccess;

pub fn call(args: &Args) -> isize {
    let pid = args.a0 as i64;
    let size = args.a1 as usize;
    let mask = args.a2 as usize;
    if let Err(e) = super::sched_common::check(pid) {
        return -e;
    }
    if size < 8 {
        return -EINVAL;
    }
    let mask64 = crate::task::get_affinity(pid as u32).unwrap_or(1);
    let m = mask64.to_le_bytes();
    if uaccess::copy_to_user(mask, m.as_ptr(), 8) != 0 {
        return -EFAULT;
    }
    8
}
