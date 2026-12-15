//! ppoll(2), x86-64 syscall 271. Linux: https://man7.org/linux/man-pages/man2/ppoll.2.html
//!
//! poll(2) plus a sigmask and an explicit timeout pointer. The kernel is
//! single-threaded and never blocks, so the sigmask and timeout are not acted
//! on; the fd-set logic is shared with poll.

use crate::syscall::sys::poll::call as poll_call;
use crate::syscall::Args;

pub fn call(args: &Args) -> isize {
    poll_call(args)
}
