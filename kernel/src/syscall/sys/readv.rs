//! readv(2), x86-64 syscall 19. Linux: https://man7.org/linux/man-pages/man2/readv.2.html
//!
//! Reads into an array of iovecs. fd validity first, then the directory
//! check, then the segments (a bad iov pointer -> EFAULT).

use crate::syscall::{sys::xvec_common, Args};

pub fn call(args: &Args) -> isize {
    xvec_common::readv(args.a0 as i32 as i64, args.a1, args.a2)
}
