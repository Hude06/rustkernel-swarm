//! munlockall(2), x86-64 syscall 152. Linux: https://man7.org/linux/man-pages/man2/mlockall.2.html
//!
//! Always succeeds.

use crate::syscall::Args;

pub fn call(_args: &Args) -> isize {
    0
}
