//! seccomp(2), x86-64 syscall 317. Linux: https://man7.org/linux/man-pages/man2/seccomp.2.html
//!
//! SECCOMP_GET_ACTION_AVAIL reports which actions a filter supports; the
//! result buffer is dereferenced, so a NULL one is -EFAULT. An unknown
//! operation is -EINVAL.

use crate::syscall::{errno::*, Args};
use crate::uaccess;

const SECCOMP_GET_ACTION_AVAIL: usize = 1;

pub fn call(args: &Args) -> isize {
    let op = args.a0;
    let flags = args.a1;
    let addr = args.a2 as usize;
    match op {
        SECCOMP_GET_ACTION_AVAIL => {
            if flags != 0 {
                return -EINVAL;
            }
            let mut v = [0u8; 1];
            if uaccess::copy_from_user(v.as_mut_ptr(), addr, 1) != 0 {
                return -EFAULT;
            }
            if uaccess::copy_to_user(addr, v.as_ptr(), 1) != 0 {
                return -EFAULT;
            }
            0
        }
        _ => -EINVAL,
    }
}
