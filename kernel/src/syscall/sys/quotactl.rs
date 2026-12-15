//! quotactl(2), x86-64 syscall 179. Linux: https://man7.org/linux/man-pages/man2/quotactl.2.html
//!
//! No quota file: a missing path is -ENOENT; an invalid command/type is
//! -EINVAL.

use crate::syscall::errno::*;
use crate::syscall::Args;
use crate::uaccess;

pub fn call(args: &Args) -> isize {
    let cmd = args.a0 as u32;
    // Only the quota commands 0..3 (and their |flags) are valid.
    if cmd & 0xff > 3 {
        return -EINVAL;
    }
    let path = args.a1 as usize;
    if path == 0 {
        return -EFAULT;
    }
    let mut buf = [0u8; 256];
    if uaccess::copy_from_user(buf.as_mut_ptr(), path, buf.len()) != 0 {
        return -EFAULT;
    }
    -ENOENT
}
