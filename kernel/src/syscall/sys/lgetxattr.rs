//! lgetxattr(2), x86-64 syscall 192. Linux: https://man7.org/linux/man-pages/man2/lgetxattr.2.html

use crate::syscall::{sys::xattr_common, Args};

pub fn call(args: &Args) -> isize {
    xattr_common::get(args.a0, args.a1, args.a2, args.a3, true)
}
