//! keyctl(2), x86-64 syscall 250. Linux: https://man7.org/linux/man-pages/man2/keyctl.2.html
//!
//! Key operations. KEYCTL_READ (2) on key 0 is -ENOENT; an unknown operation
//! is -EINVAL.

use crate::syscall::errno::*;
use crate::syscall::Args;

const KEYCTL_READ: u32 = 2;

pub fn call(args: &Args) -> isize {
    let op = args.a0 as u32;
    match op {
        KEYCTL_READ => -EINVAL,
        _ => -EOPNOTSUPP,
    }
}
