//! gettid(2), x86-64 syscall 186. Linux: https://man7.org/linux/man-pages/man2/gettid.2.html
//!
//! `/init` is single-threaded, so its thread id equals its pid, 1.

use crate::syscall::Args;

pub fn call(_args: &Args) -> isize {
    1
}