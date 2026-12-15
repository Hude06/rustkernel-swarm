//! getpgrp(2), x86-64 syscall 111. Linux: https://man7.org/linux/man-pages/man2/getpgrp.2.html
//!
//! The caller's process group. Linux's pid 1 starts in group 0 (it inherits the idle task's).

use crate::proc;
use crate::syscall::Args;

pub fn call(_args: &Args) -> isize {
    proc::with(|p| p.pgid) as isize
}
