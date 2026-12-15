//! close_range(2), x86-64 syscall 436. Linux: https://man7.org/linux/man-pages/man2/close_range.2.html
//!
//! Closes every fd in `[first, last]`. `first > last` is EINVAL; only the
//! CLOSE_RANGE_UNSHARE/CLOEXEC flags are accepted.

use crate::syscall::{errno::EINVAL, proc, Args};

const CLOSE_RANGE_UNSHARE: u32 = 0x1;
const CLOSE_RANGE_CLOEXEC: u32 = 0x2;

pub fn call(args: &Args) -> isize {
    let first = args.a0 as u32;
    let last = args.a1 as u32;
    let flags = args.a2 as u32;
    if first > last {
        return -EINVAL;
    }
    if flags & !(CLOSE_RANGE_UNSHARE | CLOSE_RANGE_CLOEXEC) != 0 {
        return -EINVAL;
    }
    proc::with(|p| {
        p.fds.close_range(first, last);
    });
    0
}
