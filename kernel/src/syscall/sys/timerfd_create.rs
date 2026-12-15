//! timerfd_create(2), x86-64 syscall 283. Linux: https://man7.org/linux/man-pages/man2/timerfd_create.2.html
//!
//! Creates a fd that signals timer expirations. The clockid must be one the
//! kernel knows (realtime, monotonic, boottime or their alarm variants);
//! flags may carry TFD_CLOEXEC/TFD_NONBLOCK only.

use crate::fs::vfs::{self, Special, O_CLOEXEC, O_NONBLOCK};
use crate::syscall::{errno::*, proc, Args};

/// TFD_CLOEXEC has the same bit as O_CLOEXEC; TFD_NONBLOCK the same as
/// O_NONBLOCK, so the flag check below reuses them.

fn valid_clock(clockid: i64) -> bool {
    // CLOCK_REALTIME 0, CLOCK_MONOTONIC 1, CLOCK_BOOTTIME 7,
    // CLOCK_REALTIME_ALARM 8, CLOCK_BOOTTIME_ALARM 9.
    matches!(clockid, 0 | 1 | 7 | 8 | 9)
}

pub fn call(args: &Args) -> isize {
    let clockid = args.a0 as i64;
    let flags = args.a1 as u32;
    if flags & !(O_CLOEXEC | O_NONBLOCK) != 0 {
        return -EINVAL;
    }
    if !valid_clock(clockid) {
        return -EINVAL;
    }
    let of = vfs::OpenFile::special_of(Special::TimerFd { interval: (0, 0), value: (0, 0) }, flags);
    proc::with(|p| p.fds.insert(of) as isize)
}
