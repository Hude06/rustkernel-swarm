//! rt_sigtimedwait(2), x86-64 syscall 128. Linux: https://man7.org/linux/man-pages/man2/rt_sigtimedwait.2.html
//!
//! Waits for a signal in the set. The kernel delivers no signals, so with a
//! zero timeout nothing is pending and this returns -EAGAIN. A NULL set is
//! -EFAULT.

use crate::syscall::errno::{EAGAIN, EFAULT, EINVAL};
use crate::syscall::Args;
use crate::uaccess;

pub fn call(args: &Args) -> isize {
    let set = args.a0 as usize;
    let sigsetsize = args.a3 as usize;
    // Linux validates sigsetsize; 0 (or a non-multiple of 8) is EINVAL.
    if sigsetsize == 0 || sigsetsize % 8 != 0 {
        return -EINVAL;
    }
    let mut buf = [0u8; 8];
    if uaccess::copy_from_user(buf.as_mut_ptr(), set, 8) != 0 {
        return -EFAULT;
    }
    -EAGAIN
}
