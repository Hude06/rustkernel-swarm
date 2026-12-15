//! fsetxattr(2), x86-64 syscall 190. Linux: https://man7.org/linux/man-pages/man2/fsetxattr.2.html

use crate::syscall::{sys::xattr_common, Args};

pub fn call(args: &Args) -> isize {
    xattr_common::fset(args.a0 as i32 as i64, args.a1, args.a2, args.a3, args.a4 as u64)
}
