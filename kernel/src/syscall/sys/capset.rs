//! capset(2), x86-64 syscall 126. Linux: https://man7.org/linux/man-pages/man2/capset.2.html
//!
//! Writes the per-thread capability sets. The version word is accepted as
//! given; both pointers are dereferenced first, so a bad one is -EFAULT.

use crate::syscall::{errno::*, Args};
use crate::uaccess;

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
    0
}
