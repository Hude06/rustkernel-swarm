//! getpid(2), x86-64 syscall 39. Linux: https://man7.org/linux/man-pages/man2/getpid.2.html
//!
//! The calling process's pid (/init is 1).

use crate::syscall::Args;

pub fn call(_args: &Args) -> isize {
    crate::task::current_pid() as isize
}
