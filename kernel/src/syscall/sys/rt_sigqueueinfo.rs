//! rt_sigqueueinfo(2), x86-64 syscall 129. Linux: https://man7.org/linux/man-pages/man2/rt_sigqueueinfo.2.html
//!
//! Queues a signal to a process. This kernel runs a single process (pid 1) and
//! delivers no signals, so a signal to self succeeds with 0 and has no effect;
//! any other target pid yields ESRCH. An invalid signal is EINVAL.

use crate::syscall::errno::{ESRCH, EINVAL, EFAULT};
use crate::syscall::Args;

pub fn call(args: &Args) -> isize {
    let pid = args.a0 as i64;
    let sig = args.a1 as u64;
    let info = args.a2 as usize;
    // Linux copies the siginfo first; a NULL info pointer is EFAULT.
    if info == 0 {
        return -EFAULT;
    }
    if sig > 64 {
        return -EINVAL;
    }
    if pid == 1 || pid == 0 || pid == -1 || pid < -1 {
        0
    } else {
        -ESRCH
    }
}
