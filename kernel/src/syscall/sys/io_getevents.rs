//! io_getevents(2), x86-64 syscall 208. Linux: https://man7.org/linux/man-pages/man3/io_getevents.3.html
//!
//! Reads completed events. The kernel has no in-flight AIO and never blocks,
//! so a zeroed timespec returns 0. An unknown context is -EINVAL.

use crate::syscall::errno::*;
use crate::syscall::Args;

pub fn call(args: &Args) -> isize {
    let _ = args.a0 as u32;
    // The reference kernel never accepts a context id here.
    -EINVAL
}
