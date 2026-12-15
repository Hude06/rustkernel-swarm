//! setpriority(2), x86-64 syscall 141. Linux: https://man7.org/linux/man-pages/man2/setpriority.2.html
//!
//! Sets the calling process's nice value. which must be PRIO_PROCESS and
//! who 0 = self; nice must be in [-20, 19]. Violations are -EINVAL (or
//! -ESRCH for a who that does not exist).

use crate::syscall::{errno::*, proc, Args};

const PRIO_PROCESS: u32 = 0;

pub fn call(args: &Args) -> isize {
    let which = args.a0 as u32;
    let who = args.a1 as i64;
    let nice = args.a2 as i64;
    if which > PRIO_PROCESS + 2 {
        return -EINVAL;
    }
    if who != 0 {
        return -ESRCH;
    }
    if nice < -20 || nice > 19 {
        return -EINVAL;
    }
    crate::proc::with(|p| p.nice = nice);
    0
}