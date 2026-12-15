//! capget(2), x86-64 syscall 125. Linux: https://man7.org/linux/man-pages/man2/capget.2.html
//!
//! Reads the per-thread capability sets. The header carries a version word;
//! anything other than the three known versions is -EINVAL. A bad header
//! pointer is -EFAULT (the version is read before anything else).

use crate::syscall::{errno::*, proc, Args};
use crate::uaccess;

const VERSIONS: [u32; 3] = [0x20080522, 0x19980330, 0x20071026];

pub fn call(args: &Args) -> isize {
    let hdr = args.a0 as usize;
    let data = args.a1 as usize;
    let mut h = [0u8; 4];
    if uaccess::copy_from_user(h.as_mut_ptr(), hdr, 4) != 0 {
        return -EFAULT;
    }
    let version = u32::from_ne_bytes(h);
    // The reference writes the current version and (zero) capability sets back
    // into the caller's buffers — even when it then rejects the input version —
    // so a following capset sees a valid version word.
    let out_ver = 0x20080522u32.to_ne_bytes();
    if uaccess::copy_to_user(hdr, out_ver.as_ptr(), 4) != 0 {
        return -EFAULT;
    }
    let mut d = [0u8; 16];
    if uaccess::copy_to_user(data, d.as_ptr(), 16) != 0 {
        return -EFAULT;
    }
    if !VERSIONS.contains(&version) {
        return -EINVAL;
    }
    let _ = proc::with(|_| ());
    0
}
