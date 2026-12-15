//! fork(2), x86-64 syscall 57. Linux: https://man7.org/linux/man-pages/man2/fork.2.html
//!
//! A child process copying the caller (see `crate::task::fork`).

use crate::syscall::Args;
use crate::task::SIGCHLD;

pub fn call(_args: &Args) -> isize {
    crate::task::fork(SIGCHLD, SIGCHLD as i32, 0, 0, 0, 0)
}
