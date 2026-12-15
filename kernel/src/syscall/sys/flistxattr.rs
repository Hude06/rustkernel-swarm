//! flistxattr(2), x86-64 syscall 196. Linux: https://man7.org/linux/man-pages/man2/flistxattr.2.html

use crate::syscall::{sys::xattr_common, Args};

pub fn call(args: &Args) -> isize {
    xattr_common::flist(args.a0 as i32 as i64, args.a1, args.a2)
}
