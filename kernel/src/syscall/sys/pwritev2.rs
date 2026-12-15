//! pwritev2(2), x86-64 syscall 328. Linux: https://man7.org/linux/man-pages/man2/pwritev2.2.html
//!
//! pwritev plus RWF flags. Linux 6.12 does not reject unknown flag bits;
//! RWF_APPEND (0x10) appends at the end of the file.

use crate::syscall::{sys::xvec_common, Args};

pub fn call(args: &Args) -> isize {
    xvec_common::pwritev2(args.a0 as i32 as i64, args.a1, args.a2, args.a3 as i64, args.a4 as u64)
}
