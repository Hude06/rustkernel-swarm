//! setpriority(2), x86-64 syscall 141. Linux: https://man7.org/linux/man-pages/man2/setpriority.2.html
//!
//! Sets the calling process's nice value (PRIO_PROCESS, who 0). Any other who
//! is -EINVAL.

use crate::syscall::{errno::*, Args};

pub fn call(args: &Args) -> isize {
    let which = args.a0 as i64;
    let nice = args.a2 as i32;
    if which != 0 {
        return -EINVAL;
    }
    crate::proc::with(|p| p.nice = nice);
    0
}
