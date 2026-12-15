//! kill(2), x86-64 syscall 62. Linux: https://man7.org/linux/man-pages/man2/kill.2.html
//!
//! Sends a signal to a process or process group: pid > 0 is that process,
//! pid == 0 the caller's process group, pid < 0 the group -pid. Signal 0 (or
//! above 64) is EINVAL; a target that does not exist is ESRCH. SIGCONT also
//! wakes stopped tasks.

use crate::signal::deliver::{self, SI_USER};
use crate::syscall::errno::{ESRCH, EINVAL};
use crate::syscall::Args;

pub fn call(args: &Args) -> isize {
    let (pid, sig) = (args.a0 as i64, args.a1 as u64);
    if sig == 0 || sig > 64 {
        return -EINVAL;
    }
    let targets = crate::task::signal_group(pid);
    if targets.is_empty() {
        return -ESRCH;
    }
    for t in targets {
        deliver::send(t, sig as usize, SI_USER, None).ok();
        if sig == 18 {
            crate::task::wake_stopped(t);
        }
    }
    0
}
