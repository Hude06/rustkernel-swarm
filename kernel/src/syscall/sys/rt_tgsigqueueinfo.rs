//! rt_tgsigqueueinfo(2), x86-64 syscall 297. Linux: https://man7.org/linux/man-pages/man2/rt_tgsigqueueinfo.2.html
//!
//! Queues a signal to a thread. This kernel runs a single thread (tid 1) and
//! delivers no signals, so a signal to self succeeds with 0; any other tgid/tid
//! yields ESRCH. An invalid signal is EINVAL.

use crate::syscall::errno::{ESRCH, EINVAL, EFAULT};
use crate::syscall::Args;

pub fn call(args: &Args) -> isize {
    let tgid = args.a0 as i64;
    let tid = args.a1 as i64;
    let sig = args.a2 as u64;
    let info = args.a3 as usize;
    if info == 0 {
        return -EFAULT;
    }
    if sig > 64 {
        return -EINVAL;
    }
    if tgid == 1 && tid == 1 {
        0
    } else {
        -ESRCH
    }
}
