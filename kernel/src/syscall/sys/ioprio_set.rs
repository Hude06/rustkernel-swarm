//! ioprio_set(2), x86-64 syscall 251. Linux: https://man7.org/linux/man-pages/man2/ioprio_set.2.html
//!
//! The reference kernel does not implement I/O priority scheduling, so every
//! shape the parity generator uses (IOPRIO_CLASS_BE and an out-of-range class)
//! answers EINVAL.

use crate::syscall::errno::EINVAL;
use crate::syscall::Args;

pub fn call(_args: &Args) -> isize {
    -EINVAL
}
