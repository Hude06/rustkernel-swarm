//! sched_setaffinity(2), x86-64 syscall 203. Linux: https://man7.org/linux/man-pages/man2/sched_setaffinity.2.html
//!
//! Sets the calling process's CPU affinity. A mask with no CPU at all is
//! -EINVAL, as Linux reports; any valid mask is accepted.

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
    let mut m = [0u8; 8];
    if uaccess::copy_from_user(m.as_mut_ptr(), mask, 8) != 0 {
        return -EFAULT;
    }
    if m.iter().all(|&b| b == 0) {
        return -EINVAL;
    }
    let mask64 = u64::from_le_bytes(m);
    if !crate::task::set_affinity(pid as u32, mask64) {
        return -ESRCH;
    }
    0
}
