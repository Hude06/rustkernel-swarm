//! kcmp(2), x86-64 syscall 312. Linux: https://man7.org/linux/man-pages/man2/kcmp.2.html
//!
//! Compares two processes. Comparing a process with itself returns 0; an
//! unknown pid is -ESRCH.

use crate::syscall::errno::*;
use crate::syscall::Args;

pub fn call(args: &Args) -> isize {
    let pid1 = args.a0 as i64;
    let pid2 = args.a1 as i64;
    if pid1 != 1 || pid2 != 1 {
        return -ESRCH;
    }
    0
}
