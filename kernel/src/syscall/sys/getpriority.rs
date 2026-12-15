//! getpriority(2), x86-64 syscall 140. Linux: https://man7.org/linux/man-pages/man2/getpriority.2.html
//!
//! Returns 20 - nice for the calling process (PRIO_PROCESS, who 0). Any other
//! who is -EINVAL. The reference starts at nice 0, so the default is 20.

use crate::syscall::{errno::*, Args};

pub fn call(args: &Args) -> isize {
    let which = args.a0 as i64;
    if which != 0 {
        return -EINVAL;
    }
    let nice = crate::proc::with(|p| p.nice);
    (20 - nice) as isize
}
