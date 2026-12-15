//! getegid(2), x86-64 syscall 108. Linux: https://man7.org/linux/man-pages/man2/getegid.2.html
//!
//! `/init` runs as root, so the effective gid is 0.

use crate::proc;
use crate::syscall::Args;

pub fn call(_args: &Args) -> isize {
    proc::with(|p| p.cred.egid) as isize
}