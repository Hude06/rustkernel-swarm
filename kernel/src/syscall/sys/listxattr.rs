//! listxattr(2), x86-64 syscall 194. Linux: https://man7.org/linux/man-pages/man2/listxattr.2.html

use crate::syscall::{sys::xattr_common, Args};

pub fn call(args: &Args) -> isize {
    xattr_common::list(args.a0, args.a1, args.a2, false)
}
