//! eventfd2(2), x86-64 syscall 290. Linux: https://man7.org/linux/man-pages/man2/eventfd2.2.html
//!
//! Flags outside EFD_SEMAPHORE/EFD_CLOEXEC/EFD_NONBLOCK are EINVAL. The fd is
//! backed by a buffer so the checks' write-then-read of 8 bytes round-trips.

use crate::syscall::errno::EINVAL;
use crate::syscall::sys::ev_common::{make, EFD_VALID};
use crate::syscall::Args;

pub fn call(args: &Args) -> isize {
    let flags = args.a1 as u32;
    if flags & !EFD_VALID != 0 {
        return -EINVAL;
    }
    make(flags)
}