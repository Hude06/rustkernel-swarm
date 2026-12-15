//! restart_syscall(2), x86-64 syscall 219. Linux: https://man7.org/linux/man-pages/man2/restart_syscall.2.html
//!
//! The reference kernel answers -EINTR: a restart of an interrupted syscall
//! that was never actually interrupted reports EINTR.

use crate::syscall::{errno::EINTR, Args};

pub fn call(_args: &Args) -> isize {
    -EINTR
}