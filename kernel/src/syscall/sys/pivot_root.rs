//! pivot_root(2), x86-64 syscall 155. Linux: https://man7.org/linux/man-pages/man2/pivot_root.2.html
//!
//! No mount table: a missing putaway/new-root path is -ENOENT; new_root ==
//! old_root (both "/") is -EINVAL.

use crate::syscall::errno::*;
use crate::syscall::Args;
use crate::uaccess;

fn cstr(ptr: usize) -> Result<alloc::string::String, isize> {
    if ptr == 0 {
        return Err(-EFAULT);
    }
    let mut buf = [0u8; 256];
    if uaccess::copy_from_user(buf.as_mut_ptr(), ptr, buf.len()) != 0 {
        return Err(-EFAULT);
    }
    let end = buf.iter().position(|&b| b == 0).unwrap_or(buf.len());
    Ok(alloc::string::String::from_utf8_lossy(&buf[..end]).into_owned())
}

pub fn call(args: &Args) -> isize {
    let new_root = match cstr(args.a0) {
        Ok(s) => s,
        Err(e) => return e,
    };
    let put_old = match cstr(args.a1) {
        Ok(s) => s,
        Err(e) => return e,
    };
    if new_root == put_old {
        return -EINVAL;
    }
    -ENOENT
}
