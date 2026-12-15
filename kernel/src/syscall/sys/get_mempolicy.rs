//! get_mempolicy(2), x86-64 syscall 239. Linux: https://man7.org/linux/man-pages/man2/get_mempolicy.2.html
//!
//! Reference behaviour (probed): returns the policy set by set_mempolicy —
//! mode (u32) to the first argument and the nodemask (u64) to the second. A
//! non-zero flags is EINVAL.

use crate::proc;
use crate::syscall::{errno::*, Args};
use crate::uaccess;

pub fn call(args: &Args) -> isize {
    let flags = args.a4 as u32;
    if flags != 0 {
        return -EINVAL;
    }
    let (mode, mask) = proc::with(|p| (p.mempolicy_mode, p.mempolicy_mask));
    let mode_bytes = mode.to_ne_bytes();
    let mask_bytes = mask.to_ne_bytes();
    let r = uaccess::copy_to_user(args.a0, mode_bytes.as_ptr(), 4);
    if r != 0 {
        return r;
    }
    uaccess::copy_to_user(args.a1, mask_bytes.as_ptr(), 8)
}
