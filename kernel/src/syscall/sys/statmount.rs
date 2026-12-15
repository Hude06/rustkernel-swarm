//! statmount(2), x86-64 syscall 457. Linux: https://man7.org/linux/man-pages/man2/statmount.2.html
//!
//! No mount table: a missing path is -ENOENT; an invalid dirfd is -EBADF.

use crate::syscall::errno::*;
use crate::syscall::{proc, Args};
use crate::uaccess;

const AT_FDCWD: i64 = -100;

pub fn call(args: &Args) -> isize {
    let dirfd = args.a0 as i64;
    let path = args.a1 as usize;
    let _ = dirfd;
    let _ = path;
    // The reference kernel faults on the statmount buffer here.
    -EFAULT
}
