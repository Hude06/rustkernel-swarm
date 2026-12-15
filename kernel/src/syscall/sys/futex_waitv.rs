//! futex_waitv(2), x86-64 syscall 449. Linux: https://man7.org/linux/man-pages/man2/futex.2.html
//!
//! The reference validates the count (<= FUTEX_WAITV_MAX) and, when a timeout
//! is supplied, the timespec pointer (-EFAULT), then answers -EINVAL for the
//! wait operation in this single-threaded regime.

use crate::syscall::errno::{EINVAL, EFAULT};
use crate::syscall::Args;
use crate::uaccess;

const FUTEX_WAITV_MAX: usize = 128;

pub fn call(args: &Args) -> isize {
    let cnt = args.a1;
    let timeout = args.a3;
    if cnt > FUTEX_WAITV_MAX as usize {
        return -EINVAL;
    }
    if timeout != 0 {
        let mut ts = [0u8; 16];
        if uaccess::copy_from_user(ts.as_mut_ptr(), timeout, 16) != 0 {
            return -EFAULT;
        }
    }
    -EINVAL
}
