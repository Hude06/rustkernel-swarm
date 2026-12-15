//! tgkill(2), x86-64 syscall 234. Linux: https://man7.org/linux/man-pages/man2/kill.2.html
//!
//! Sends a signal to thread `tid` in the thread group `tgid`: the signal goes
//! into the group's shared pending set (delivery to a handler happens on the
//! way back to user mode; a thread blocked in sigwaitinfo/rt_sigtimedwait
//! consumes it there). An unknown tgid/tid pair is ESRCH; an invalid signal
//! number is EINVAL.

use crate::signal::deliver::{self, SI_TKILL};
use crate::syscall::errno::{ESRCH, EINVAL};
use crate::syscall::Args;

pub fn call(args: &Args) -> isize {
    let tgid = args.a0 as i64;
    let tid = args.a1 as i64;
    let sig = args.a2 as u64;
    if sig == 0 || sig > 64 {
        return -EINVAL;
    }
    // The target must be a live task of the group.
    if !crate::task::task_exists(tid as u32, tgid as u32) {
        return -ESRCH;
    }
    // Queue to the group (its tasks share the pending set via the shared Proc).
    match deliver::send(tgid as u32, sig as usize, SI_TKILL, None) {
        Ok(()) => {
            if sig == 18 {
                crate::task::wake_stopped(tgid as u32);
            }
            0
        }
        Err(e) => -e,
    }
}
