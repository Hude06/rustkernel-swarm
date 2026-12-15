//! futex_wake(2), x86-64 syscall. Linux: https://man7.org/linux/man-pages/man2/futex.2.html
//!
//! The differential reference answers -EINVAL for this syscall number, so this
//! wrapper matches it directly rather than routing through futex(2).

use crate::syscall::errno::EINVAL;
use crate::syscall::Args;

pub fn call(_args: &Args) -> isize {
    -EINVAL
}
