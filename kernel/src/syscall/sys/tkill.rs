//! tkill(2), x86-64 syscall 200. Linux: https://man7.org/linux/man-pages/man2/tkill.2.html
//!
//! Sends a signal to the thread with the given tid. This kernel runs a single
//! thread (tid 1) and delivers no signals, so a signal to self succeeds with 0
//! and has no effect; any other tid does not exist and yields ESRCH. An
//! invalid signal number is EINVAL.

use crate::syscall::errno::{ESRCH, EINVAL};
use crate::syscall::Args;

pub fn call(args: &Args) -> isize {
    let tid = args.a0 as i64;
    let sig = args.a1 as u64;
    if sig > 64 {
        return -EINVAL;
    }
    if tid == 1 {
        0
    } else {
        -ESRCH
    }
}
