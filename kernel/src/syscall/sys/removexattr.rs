//! removexattr(2), x86-64 syscall 197. Linux: https://man7.org/linux/man-pages/man2/removexattr.2.html

use crate::syscall::{sys::xattr_common, Args};

pub fn call(args: &Args) -> isize {
    xattr_common::remove(args.a0, args.a1, false)
}
