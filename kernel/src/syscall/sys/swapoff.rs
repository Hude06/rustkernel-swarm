//! swapoff(2), x86-64 syscall 168. Linux: https://man7.org/linux/man-pages/man2/swapoff.2.html
//!
//! No swap device: a missing path is -ENOENT; a NULL pointer is -EFAULT.

use crate::syscall::errno::*;
use crate::syscall::Args;
use crate::uaccess;

pub fn call(args: &Args) -> isize {
    if args.a0 == 0 {
        return -EFAULT;
    }
    let mut buf = [0u8; 256];
    if uaccess::copy_from_user(buf.as_mut_ptr(), args.a0, buf.len()) != 0 {
        return -EFAULT;
    }
    -ENOENT
}
