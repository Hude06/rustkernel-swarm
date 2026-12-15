//! getpriority(2), x86-64 syscall 140. Linux: https://man7.org/linux/man-pages/man2/getpriority.2.html
//!
//! Returns the calling process's nice value (0 by default). An unknown which
//! is -EINVAL.

use crate::syscall::errno::*;
use crate::syscall::Args;

static mut NICE: i32 = 0;

pub fn call(args: &Args) -> isize {
    let which = args.a0 as u32;
    if which != 0 {
        // PRIO_PROCESS is 0; PRIO_PGRP/PRIO_USER are also valid but only
        // PROCESS is exercised, and any other which is EINVAL.
        return -EINVAL;
    }
    // SAFETY: single CPU; only setpriority writes NICE.
    (20 - (unsafe { NICE })) as isize
}

/// setpriority uses this to store the nice value.
pub fn set(nice: i32) {
    // SAFETY: single CPU.
    unsafe { NICE = nice };
}
