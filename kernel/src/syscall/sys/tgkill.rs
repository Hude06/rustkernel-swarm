//! tgkill(2), x86-64 syscall 234. Linux: https://man7.org/linux/man-pages/man2/kill.2.html
//!
//! Sends a signal to thread `tid` of process `tgid`; both must name the same
//! task (this kernel has no threads yet, so tgid == tid).

use crate::signal::deliver::{self, SI_TKILL};
use crate::syscall::errno::{ESRCH, EINVAL};
use crate::syscall::Args;

pub fn call(args: &Args) -> isize {
    let (tgid, tid, sig) = (args.a0 as i64, args.a1 as i64, args.a2 as u64);
    if sig == 0 || sig > 64 {
        return -EINVAL;
    }
    if tgid != tid {
        return -ESRCH;
    }
    match deliver::send(tid as u32, sig as usize, SI_TKILL, None) {
        Ok(()) => {
            if sig == 18 {
                crate::task::wake_stopped(tid as u32);
            }
            0
        }
        Err(e) => -e,
    }
}
