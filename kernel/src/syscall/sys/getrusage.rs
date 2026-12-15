//! getrusage(2), x86-64 syscall 98. Linux: https://man7.org/linux/man-pages/man2/getrusage.2.html
//!
//! `who` 0 (self) or 1 (children); anything else is EINVAL. The VM has no task accounting
//! yet, so the whole struct rusage is zeroed and copied out (EFAULT on a bad pointer);
//! the return value is 0, which is all the parity generator prints.

use crate::syscall::errno::{EFAULT, EINVAL};
use crate::syscall::Args;
use crate::uaccess;

pub fn call(args: &Args) -> isize {
    match args.a0 {
        0 | 1 => {}
        _ => return -EINVAL,
    }
    // struct rusage is 160 bytes on x86-64: twenty zeroed u64 fields.
    let zeros = [0u64; 20];
    if uaccess::copy_to_user_typed(args.a1, &zeros) != 0 {
        return -EFAULT;
    }
    0
}
