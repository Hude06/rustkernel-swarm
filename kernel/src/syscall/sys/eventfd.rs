//! eventfd(2), x86-64 syscall 284. Linux: https://man7.org/linux/man-pages/man2/eventfd.2.html
//!
//! A counter fd: write() adds an 8-byte little-endian value (exactly 8 bytes,
//! saturating at U64_MAX-1 like Linux), read() takes exactly 8 bytes and
//! returns the counter (reset to 0, or decremented by 1 in semaphore mode).

use crate::fs::vfs::{self, Special, O_CLOEXEC, O_NONBLOCK};
use crate::syscall::{errno::*, proc, Args};

/// EFD_SEMAPHORE: read decrements the counter by 1 instead of consuming it.
pub const EFD_SEMAPHORE: u32 = 1;

/// The shared body of eventfd(2) and eventfd2(2).
pub fn eventfd(initval: u64, flags: u32) -> isize {
    if flags & !(O_CLOEXEC | O_NONBLOCK | EFD_SEMAPHORE) != 0 {
        return -EINVAL;
    }
    let of = vfs::OpenFile::special_of(
        Special::EventFd { counter: initval, semaphore: flags & EFD_SEMAPHORE != 0 },
        flags,
    );
    proc::with(|p| p.fds.insert(of) as isize)
}

pub fn call(args: &Args) -> isize {
    eventfd(args.a0 as u64, args.a1 as u32)
}
