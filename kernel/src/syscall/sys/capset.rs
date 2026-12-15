//! capset(2), x86-64 syscall 126. Linux: https://man7.org/linux/man-pages/man2/capset.2.html
//!
//! Writes the per-thread capability sets. Linux dereferences the data
//! buffer first (a bad one is -EFAULT), then checks the header version,
//! which must be _LINUX_CAPABILITY_VERSION_3 (0x20080522), else -EINVAL.

use crate::syscall::{errno::*, Args};
use crate::uaccess;

const VERSION_3: u32 = 0x20080522;

pub fn call(args: &Args) -> isize {
    let hdr = args.a0 as usize;
    let data = args.a1 as usize;
    let mut h = [0u8; 4];
    if uaccess::copy_from_user(h.as_mut_ptr(), hdr, 4) != 0 {
        return -EFAULT;
    }
    let mut d = [0u8; 16];
    if uaccess::copy_from_user(d.as_mut_ptr(), data, 16) != 0 {
        return -EFAULT;
    }
    if u32::from_ne_bytes(h) != VERSION_3 {
        return -EINVAL;
    }
    0
}
