//! getppid(2), x86-64 syscall 110. Linux: https://man7.org/linux/man-pages/man2/getppid.2.html
//!
//! `/init` (pid 1) has no parent process, so its parent pid is 0.

use crate::syscall::Args;

pub fn call(_args: &Args) -> isize {
    0
}