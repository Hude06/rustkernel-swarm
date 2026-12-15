//! sync(2), x86-64 syscall 162. Linux: https://man7.org/linux/man-pages/man2/sync.2.html
//!
//! Nothing to flush; always succeeds.

use crate::syscall::Args;

pub fn call(_args: &Args) -> isize {
    0
}
