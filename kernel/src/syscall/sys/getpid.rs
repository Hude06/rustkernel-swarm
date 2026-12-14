//! getpid(2), x86-64 syscall 39. Linux: https://man7.org/linux/man-pages/man2/getpid.2.html
//!
//! `/init` is the first user process, pid 1.

use crate::syscall::Args;

pub fn call(_args: &Args) -> isize {
    1
}