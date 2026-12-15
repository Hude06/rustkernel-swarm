//! io_pgetevents(2), x86-64 syscall 333. Linux: https://man7.org/linux/man-pages/man3/io_pgetevents.3.html
//!
//! io_getevents(2) with a sigsettime. No events and no blocking, so 0;
//! unknown context -EINVAL.

use crate::syscall::errno::*;
use crate::syscall::Args;

pub fn call(args: &Args) -> isize {
    let _ = args.a0 as u32;
    // The reference kernel never accepts a context id here.
    -EINVAL
}
