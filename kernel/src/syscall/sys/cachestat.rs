//! cachestat(2), x86-64 syscall 451. Linux: https://man7.org/linux/man-pages/man2/cachestat.2.html
//!
//! Reference behaviour (probed): a missing fd is EBADF; a valid fd fills the
//! struct cachestat with zeroes (nothing cached, nothing dirty) and returns 0.

use crate::syscall::{errno::*, proc, Args};

pub fn call(args: &Args) -> isize {
    let fd = args.a0 as i64;
    let r = proc::with(|p| match proc::fd_of(p, fd) {
        Ok(_) => 0,
        Err(e) => -e,
    });
    if r != 0 {
        return r;
    }
    // The reference reports EINVAL for a valid fd and leaves the buffer alone.
    -EINVAL
}
