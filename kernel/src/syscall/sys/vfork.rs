//! vfork(2), x86-64 syscall 58. Linux: https://man7.org/linux/man-pages/man2/vfork.2.html
//!
//! A copying fork whose parent waits for the child to exec or exit.

use crate::syscall::Args;
use crate::task::{CLONE_VFORK, CLONE_VM, SIGCHLD};

pub fn call(_args: &Args) -> isize {
    crate::task::fork(CLONE_VM | CLONE_VFORK | SIGCHLD, SIGCHLD as i32, 0, 0, 0, 0)
}
