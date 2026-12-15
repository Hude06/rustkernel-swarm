//! getuid(2), x86-64 syscall 102. Linux: https://man7.org/linux/man-pages/man2/getuid.2.html
//!
//! `/init` runs as root, so the real uid is 0.

use crate::proc;
use crate::syscall::Args;

pub fn call(_args: &Args) -> isize {
    proc::with(|p| p.cred.uid) as isize
}