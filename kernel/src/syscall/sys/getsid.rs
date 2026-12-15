//! getsid(2), x86-64 syscall 124. Linux: https://man7.org/linux/man-pages/man2/getsid.2.html
//!
//! `pid` 0 or the caller's pid -> the caller's session; any other pid -> ESRCH. Linux's pid 1
//! starts in session 0.

use crate::proc;
use crate::syscall::errno::ESRCH;
use crate::syscall::Args;

pub fn call(args: &Args) -> isize {
    let pid = args.a0 as i32;
    if pid != 0 && pid as isize != super::getpid::call(args) {
        return -ESRCH;
    }
    proc::with(|p| p.sid) as isize
}
