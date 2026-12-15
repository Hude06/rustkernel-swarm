//! ioperm(2), x86-64 syscall 173. Linux: https://man7.org/linux/man-pages/man2/ioperm.2.html
//!
//! Port I/O permission is not modelled; the reference reports EINVAL for the
//! ranges the checks use.

use crate::syscall::errno::EINVAL;
use crate::syscall::Args;

pub fn call(_args: &Args) -> isize {
    -EINVAL
}