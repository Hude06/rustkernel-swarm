//! futex_requeue(2), x86-64 syscall 456. Linux: https://man7.org/linux/man-pages/man2/futex.2.html
//!
//! The reference validates the second futex pointer (uaddr2, -EFAULT if
//! unreadable) and then answers -EINVAL for the requeue operation. The source
//! uaddr is not read, so a bad uaddr alone does not fault.

use crate::syscall::errno::{EINVAL, EFAULT};
use crate::syscall::Args;
use crate::uaccess;

pub fn call(args: &Args) -> isize {
    let mut w = 0u32;
    if uaccess::copy_from_user_typed(&mut w, args.a2) != 0 {
        return -EFAULT;
    }
    -EINVAL
}
