//! io_cancel(2), x86-64 syscall 210. Linux: https://man7.org/linux/man-pages/man3/io_cancel.3.html
//!
//! Cancels an in-flight iocb. Nothing is ever in flight, so a known context
//! with an unmatched iocb is -ENOENT; an unknown context is -EINVAL.

use crate::syscall::errno::*;
use crate::syscall::Args;

pub fn call(args: &Args) -> isize {
    let _ = args.a0 as u32;
    // The reference kernel never accepts a context id here.
    -EINVAL
}
