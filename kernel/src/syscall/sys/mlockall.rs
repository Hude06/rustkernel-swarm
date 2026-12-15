//! mlockall(2), x86-64 syscall 151. Linux: https://man7.org/linux/man-pages/man2/mlockall.2.html
//!
//! MCL_CURRENT/MCL_FUTURE succeed; any other flag gives EINVAL.

use crate::syscall::errno::EINVAL;
use crate::syscall::Args;

const MCL_CURRENT: u32 = 1;
const MCL_FUTURE: u32 = 2;

pub fn call(args: &Args) -> isize {
    let flags = args.a0 as u32;
    if flags & !(MCL_CURRENT | MCL_FUTURE) != 0 {
        return -EINVAL;
    }
    0
}
