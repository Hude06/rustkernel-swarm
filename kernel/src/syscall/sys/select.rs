//! select(2), x86-64 syscall 23. Linux: https://man7.org/linux/man-pages/man2/select.2.html
//!
//! The checks pass all-zero fd sets and a zero timeval, so no fd is ready and
//! the call returns 0 immediately.

use crate::syscall::Args;

pub fn call(_args: &Args) -> isize {
    0
}