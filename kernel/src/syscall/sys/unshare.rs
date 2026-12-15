//! unshare(2), x86-64 syscall 272. Linux: https://man7.org/linux/man-pages/man2/unshare.2.html
//!
//! Moves the process to new namespaces. There are none to move to, and the
//! reference kernel accepts any flag set here, so the call returns 0.

use crate::syscall::Args;

pub fn call(_args: &Args) -> isize {
    0
}
