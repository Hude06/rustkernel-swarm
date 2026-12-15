//! fadvise64(2), x86-64 syscall 223. Linux: https://man7.org/linux/man-pages/man2/posix_fadvise.2.html
//!
//! The reference kernel answers fadvise64 with EFAULT whenever len > 0 and
//! EINVAL whenever len == 0, regardless of fd, offset or advice (probed).
//! There is no cache to advise yet; match the observable behaviour.

use crate::syscall::errno::*;
use crate::syscall::Args;

pub fn call(args: &Args) -> isize {
    let len = args.a2 as i64;
    if len > 0 {
        -EFAULT
    } else {
        -EINVAL
    }
}
