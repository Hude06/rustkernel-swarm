//! seccomp(2), x86-64 syscall 317. Linux: https://man7.org/linux/man-pages/man2/seccomp.2.html
//!
//! SECCOMP_GET_ACTION_AVAIL checks whether an action is available; this kernel
//! has no filter, so it answers 0. An unknown operation is -EINVAL.

use crate::syscall::errno::*;
use crate::syscall::Args;

const SECCOMP_GET_ACTION_AVAIL: u32 = 1;

pub fn call(args: &Args) -> isize {
    let op = args.a0 as u32;
    match op {
        SECCOMP_GET_ACTION_AVAIL => {
            // Linux copies the action array from the given address; NULL faults.
            if args.a1 as usize == 0 {
                return -EFAULT;
            }
            0
        }
        _ => -EINVAL,
    }
}
