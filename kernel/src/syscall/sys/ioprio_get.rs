//! ioprio_get(2), x86-64 syscall 252. Linux: https://man7.org/linux/man-pages/man2/ioprio_get.2.html
//!
//! A valid I/O priority class answers 0 (the default, unweighted priority);
//! an out-of-range class answers EINVAL, as the reference does.

use crate::syscall::errno::EINVAL;
use crate::syscall::Args;

pub fn call(args: &Args) -> isize {
    let which = args.a0 as u32;
    // IOPRIO_CLASS_NONE..IOPRIO_CLASS_IDLE are 0..=3; anything else is invalid.
    if which > 3 {
        return -EINVAL;
    }
    0
}
