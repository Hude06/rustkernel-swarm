//! set_mempolicy(2), x86-64 syscall 238. Linux: https://man7.org/linux/man-pages/man2/set_mempolicy.2.html
//!
//! Reference behaviour (probed): mode must be MPOL_PREFERRED(1), MPOL_BIND(2)
//! or MPOL_INTERLEAVE(3); DEFAULT(0) and anything else is EINVAL. The nodemask
//! is stored for get_mempolicy; the trailing flags argument is not validated.

use crate::proc;
use crate::syscall::{errno::*, Args};
use crate::uaccess;

pub fn call(args: &Args) -> isize {
    let mode = args.a0 as u32;
    if mode != 1 && mode != 2 && mode != 3 {
        return -EINVAL;
    }
    let mut mask = [0u8; 8];
    let r = uaccess::copy_from_user(mask.as_mut_ptr(), args.a1, 8);
    if r != 0 {
        return r;
    }
    let m = u64::from_ne_bytes(mask);
    proc::with(|p| {
        p.mempolicy_mode = mode;
        p.mempolicy_mask = m;
    });
    0
}
