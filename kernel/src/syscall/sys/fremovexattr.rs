//! fremovexattr(2), x86-64 syscall 199. Linux: https://man7.org/linux/man-pages/man2/fremovexattr.2.html

use crate::syscall::{sys::xattr_common, Args};

pub fn call(args: &Args) -> isize {
    xattr_common::fremove(args.a0 as i32 as i64, args.a1)
}
