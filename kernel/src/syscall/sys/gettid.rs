//! gettid(2), x86-64 syscall 186. Linux: https://man7.org/linux/man-pages/man2/gettid.2.html
//!
//! Tasks are single-threaded processes: the tid is the pid.

use crate::syscall::Args;

pub fn call(_args: &Args) -> isize {
    crate::task::current_pid() as isize
}
