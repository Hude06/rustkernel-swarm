//! setsid(2), x86-64 syscall 112. Linux: https://man7.org/linux/man-pages/man2/setsid.2.html
//!
//! A process-group leader (pgid == pid) -> EPERM. Otherwise the caller becomes leader of a new
//! session and group, both numbered by its pid, which is returned.

use crate::proc;
use crate::syscall::errno::EPERM;
use crate::syscall::Args;

pub fn call(args: &Args) -> isize {
    let pid = super::getpid::call(args) as u32;
    proc::with(|p| {
        if p.pgid == pid {
            return -EPERM;
        }
        p.pgid = pid;
        p.sid = pid;
        pid as isize
    })
}
