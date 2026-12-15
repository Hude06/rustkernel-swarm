//! umount2(2), x86-64 syscall 166. Linux: https://man7.org/linux/man-pages/man2/umount2.2.html
//!
//! No mount table: a missing target is -ENOENT; an invalid flag is -EINVAL.

use crate::syscall::errno::*;
use crate::syscall::Args;
use crate::uaccess;

pub fn call(args: &Args) -> isize {
    let flags = args.a1 as u32;
    if flags & !(0x1 | 0x2 | 0x4 | 0x8 | 0x10 | 0x20) != 0 {
        return -EINVAL;
    }
    if args.a0 == 0 {
        return -EFAULT;
    }
    let mut buf = [0u8; 256];
    if uaccess::copy_from_user(buf.as_mut_ptr(), args.a0, buf.len()) != 0 {
        return -EFAULT;
    }
    -ENOENT
}
