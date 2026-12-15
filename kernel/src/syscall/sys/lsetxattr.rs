//! lsetxattr(2), x86-64 syscall 189. Linux: https://man7.org/linux/man-pages/man2/lsetxattr.2.html

use crate::syscall::{sys::xattr_common, Args};

pub fn call(args: &Args) -> isize {
    xattr_common::set(args.a0, args.a1, args.a2, args.a3, args.a4 as u64, true)
}
