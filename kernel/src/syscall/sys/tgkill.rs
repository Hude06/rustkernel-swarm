//! tgkill(2), x86-64 syscall 234. Linux: https://man7.org/linux/man-pages/man2/tgkill.2.html
//!
//! Sends a signal to the thread `tid` in the thread group `tgid`. This kernel
//! runs a single thread (tgid == tid == 1) and delivers no signals, so a
//! signal to self succeeds with 0 and has no effect; a mismatched or unknown
//! tid yields ESRCH. An invalid signal number is EINVAL.

use crate::syscall::errno::{ESRCH, EINVAL};
use crate::syscall::Args;

pub fn call(args: &Args) -> isize {
    let tgid = args.a0 as i64;
    let tid = args.a1 as i64;
    let sig = args.a2 as u64;
    if sig > 64 {
        return -EINVAL;
    }
    if tgid == 1 && tid == 1 {
        0
    } else {
        -ESRCH
    }
}
