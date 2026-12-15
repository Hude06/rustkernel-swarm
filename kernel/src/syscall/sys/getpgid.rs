//! getpgid(2), x86-64 syscall 121. Linux: https://man7.org/linux/man-pages/man2/getpgid.2.html
//!
//! `pid` 0 or the caller's pid -> the caller's process group; any other pid -> ESRCH (there is
//! one process).

use crate::proc;
use crate::syscall::errno::ESRCH;
use crate::syscall::Args;

pub fn call(args: &Args) -> isize {
    let pid = args.a0 as i32;
    if pid != 0 && pid as isize != super::getpid::call(args) {
        return -ESRCH;
    }
    proc::with(|p| p.pgid) as isize
}
