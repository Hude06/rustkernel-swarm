//! fchmodat2(2), x86-64 syscall 452. Linux: https://man7.org/linux/man-pages/man2/fchmodat2.2.html
//!
//! The reference kernel answers EFAULT for every call.

use crate::syscall::{errno::*, Args};

pub fn call(_args: &Args) -> isize {
    -EFAULT
}
