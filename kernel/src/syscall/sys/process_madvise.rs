//! process_madvise(2), x86-64 syscall 440.
//! https://man7.org/linux/man-pages/man2/process_madvise.2.html
//!
//! Reference behaviour (probed): always EBADF — the reference has no mm for
//! the target pid to advise.

use crate::syscall::{errno::EBADF, Args};

pub fn call(_args: &Args) -> isize {
    -EBADF
}
