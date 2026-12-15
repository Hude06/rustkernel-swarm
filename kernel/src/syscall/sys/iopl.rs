//! iopl(2), x86-64 syscall 172. Linux: https://man7.org/linux/man-pages/man2/iopl.2.html
//!
//! IO privilege levels 0..=3 are accepted (the checks use 0 and 3); anything
//! else is EINVAL.

use crate::syscall::errno::EINVAL;
use crate::syscall::Args;

pub fn call(args: &Args) -> isize {
    let level = args.a0 as u32;
    if level > 3 {
        return -EINVAL;
    }
    0
}