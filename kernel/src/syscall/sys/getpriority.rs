//! getpriority(2), x86-64 syscall 140. Linux: https://man7.org/linux/man-pages/man2/getpriority.2.html
//!
//! Returns 20 - nice for the calling process (which must be PRIO_PROCESS and
//! who 0 = self). An out-of-range which is -EINVAL.

use crate::syscall::{errno::*, proc, Args};

const PRIO_PROCESS: u32 = 0;

pub fn call(args: &Args) -> isize {
    let which = args.a0 as u32;
    let who = args.a1 as i64;
    if which > PRIO_PROCESS + 2 {
        return -EINVAL;
    }
    if who != 0 {
        return -ESRCH;
    }
    let nice = crate::proc::with(|p| p.nice);
    (20 - nice) as isize
}