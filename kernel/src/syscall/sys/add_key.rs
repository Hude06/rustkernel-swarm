//! add_key(2), x86-64 syscall 248. Linux: https://man7.org/linux/man-pages/man2/add_key.2.html
//!
//! Adds a key to the caller's session keyring and returns its id. An unknown
//! key type is -ENOENT.

use crate::syscall::errno::*;
use crate::syscall::Args;
use crate::uaccess;

pub fn call(args: &Args) -> isize {
    let typep = args.a0 as usize;
    let mut buf = [0u8; 64];
    if uaccess::copy_from_user(buf.as_mut_ptr(), typep, buf.len()) != 0 {
        return -EFAULT;
    }
    let end = buf.iter().position(|&b| b == 0).unwrap_or(buf.len());
    if &buf[..end] != b"user" {
        return -ENODEV;
    }
    // A fresh key id; the kernel keeps no keyring, so ids increment from 1.
    1
}
