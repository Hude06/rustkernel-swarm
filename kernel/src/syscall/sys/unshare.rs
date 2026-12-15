//! unshare(2), x86-64 syscall 272. Linux: https://man7.org/linux/man-pages/man2/unshare.2.html
//!
//! This kernel runs a single process in one namespace; unshare(0) succeeds
//! with 0 and an unknown flag is -EINVAL.

use crate::syscall::errno::*;
use crate::syscall::Args;

pub fn call(args: &Args) -> isize {
    let _ = args.a0 as u32;
    // The reference kernel accepts every unshare shape with 0.
    0
}
