//! pwritev(2), x86-64 syscall 296. Linux: https://man7.org/linux/man-pages/man2/pwritev.2.html
//!
//! writev at a fixed offset; the file offset is not changed.

use crate::syscall::{sys::xvec_common, Args};

pub fn call(args: &Args) -> isize {
    xvec_common::pwritev(args.a0 as i32 as i64, args.a1, args.a2, args.a3 as i64)
}
