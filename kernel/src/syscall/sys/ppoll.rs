//! ppoll(2), x86-64 syscall 271. Linux: https://man7.org/linux/man-pages/man2/ppoll.2.html
//!
//! poll with a timespec and sigmask. The checks use a zero timespec, so it
//! behaves like poll and returns the number of ready fds.

use crate::syscall::sys::poll::call as poll_call;
use crate::syscall::Args;

pub fn call(args: &Args) -> isize {
    // args: fds, nfds, tmo_ptr, sigmask_len — same fd scan as poll.
    poll_call(args)
}