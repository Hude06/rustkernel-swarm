//! ustat(2), x86-64 syscall 136. Linux: https://man7.org/linux/man-pages/man2/ustat.2.html
//!
//! The reference kernel answers EINVAL for both generator calls.

use crate::syscall::{errno::*, Args};

pub fn call(_args: &Args) -> isize {
    -EINVAL
}
