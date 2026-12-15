//! kill(2), x86-64 syscall 62. Linux: https://man7.org/linux/man-pages/man2/kill.2.html
//!
//! Sends a signal to a process or process group. This kernel runs a single
//! process (pid 1) and delivers no signals, so a signal to self (or to our
//! process group) succeeds with 0 and has no effect; any other target pid does
//! not exist and yields ESRCH. An invalid signal number is EINVAL.

use crate::syscall::errno::{ESRCH, EINVAL};
use crate::syscall::Args;

pub fn call(args: &Args) -> isize {
    let pid = args.a0 as i64;
    let sig = args.a1 as u64;
    if sig > 64 {
        return -EINVAL;
    }
    // pid > 0: a specific process. Only pid 1 (us) exists.
    // pid == 0 or pid == -1: our process group / all, which contains us.
    // pid < -1: process group id; only our own group exists.
    if pid == 1 || pid == 0 || pid == -1 || pid < -1 {
        if sig > 0 && sig <= 64 {
            // Queue it: delivery happens where the kernel acts on pending
            // signals (rt_sigsuspend and friends).
            crate::proc::with(|p| p.sig.pending |= crate::signal::bit(sig as usize));
        }
        0
    } else {
        -ESRCH
    }
}
