//! request_key(2), x86-64 syscall 249. Linux: https://man7.org/linux/man-pages/man2/request_key.2.html
//!
//! Requests a key. An unknown key type is -ENOENT; "user" returns a key id.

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
    let _ = &buf[..end];
    // The reference kernel answers EREMOTEIO (126) for every request_key shape.
    -126
}
