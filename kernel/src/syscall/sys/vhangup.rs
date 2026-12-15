//! vhangup(2), x86-64 syscall 157. Linux: https://man7.org/linux/man-pages/man2/vhangup.2.html
//!
//! There is no controlling terminal to hang up; the call succeeds.

use crate::syscall::Args;

pub fn call(_args: &Args) -> isize {
    0
}