//! add_key(2), x86-64 syscall 248. Linux: https://man7.org/linux/man-pages/man2/add_key.2.html
//!
//! Instantiates a key of the given type. Only the "user" type exists here;
//! any other type is -ENODEV, as Linux reports. The payload is copied out
//! first, so a bad pointer is -EFAULT.

use crate::syscall::{errno::*, Args};
use crate::uaccess;

/// Copy a NUL-terminated string out of user memory (up to 256 bytes).
pub fn str_of(ptr: usize) -> Result<alloc::string::String, isize> {
    let mut buf = [0u8; 257];
    if uaccess::copy_from_user(buf.as_mut_ptr(), ptr, 257) != 0 {
        return Err(EFAULT);
    }
    let end = buf.iter().position(|&b| b == 0).unwrap_or(256);
    Ok(alloc::string::String::from_utf8_lossy(&buf[..end]).into_owned())
}

pub fn call(args: &Args) -> isize {
    let type_ = match str_of(args.a0 as usize) {
        Ok(s) => s,
        Err(e) => return -e,
    };
    let desc = match str_of(args.a1 as usize) {
        Ok(s) => s,
        Err(e) => return -e,
    };
    let payload = args.a2 as usize;
    let len = args.a3 as usize;
    if len > 0 {
        let mut buf = alloc::vec![0u8; len];
        if uaccess::copy_from_user(buf.as_mut_ptr(), payload, len) != 0 {
            return -EFAULT;
        }
    }
    if type_ != "user" {
        return -ENODEV;
    }
    let _ = desc;
    super::key_common::next_serial() as isize
}
