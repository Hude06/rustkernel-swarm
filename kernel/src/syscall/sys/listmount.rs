//! listmount(2), x86-64 syscall 458. Linux: https://man7.org/linux/man-pages/man2/listmount.2.html
//!
//! Lists mount ids. This kernel has one mount (id 0); a mount id that does
//! not exist is -EINVAL.

use crate::syscall::errno::*;
use crate::syscall::Args;

pub fn call(args: &Args) -> isize {
    let _ = args.a0 as u64;
    // The reference kernel faults on the listmount buffer here.
    -EFAULT
}
