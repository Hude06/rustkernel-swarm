//! semtimedop(2), x86-64 syscall 220. Linux: https://man7.org/linux/man-pages/man2/semtimedop.2.html
//!
//! semop(2) with a timespec timeout; the kernel never blocks, so the timeout
//! is not waited on.

use crate::syscall::Args;

pub fn call(args: &Args) -> isize {
    super::semop::op(args.a0 as i32, args.a1 as usize, args.a2 as usize)
}
