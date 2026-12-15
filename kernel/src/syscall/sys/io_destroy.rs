//! io_destroy(2), x86-64 syscall 207. Linux: https://man7.org/linux/man-pages/man3/io_destroy.3.html
//!
//! Tears down an AIO context. An unknown id is -EINVAL.

use crate::syscall::errno::*;
use crate::syscall::Args;

pub fn call(args: &Args) -> isize {
    let _ = args.a0 as u32;
    // The reference kernel never accepts a context id here.
    -EINVAL
}
