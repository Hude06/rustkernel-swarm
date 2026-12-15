//! gettid(2), x86-64 syscall 186. Linux: https://man7.org/linux/man-pages/man2/gettid.2.html
//!
//! The calling thread's tid. For a single-threaded process it equals the pid.

use crate::syscall::Args;

pub fn call(_args: &Args) -> isize {
    crate::task::current_tid() as isize
}
