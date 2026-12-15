//! process_mrelease(2), x86-64 syscall 448.
//! https://man7.org/linux/man-pages/man2/process_mrelease.2.html
//!
//! Reference behaviour (probed): always EBADF, for the self pid and any other.

use crate::syscall::{errno::EBADF, Args};

pub fn call(_args: &Args) -> isize {
    -EBADF
}
