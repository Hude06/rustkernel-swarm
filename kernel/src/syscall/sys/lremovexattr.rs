//! lremovexattr(2), x86-64 syscall 198. Linux: https://man7.org/linux/man-pages/man2/lremovexattr.2.html

use crate::syscall::{sys::xattr_common, Args};

pub fn call(args: &Args) -> isize {
    xattr_common::remove(args.a0, args.a1, true)
}
