//! Shared helper for the event fds (eventfd, signalfd, timerfd, inotify):
//! allocate a pipe-backed fd and insert it into the process table.

use crate::fs::vfs;
use crate::syscall::proc;

/// Create an event fd with the given open flags and return its number.
pub fn make(flags: u32) -> isize {
    proc::with(|p| {
        let of = vfs::event_file(flags);
        p.fds.insert(of) as isize
    })
}

/// Valid eventfd flags: EFD_SEMAPHORE | EFD_CLOEXEC | EFD_NONBLOCK.
pub const EFD_VALID: u32 = 0x1 | 0x80000 | 0x800;
/// Valid inotify/signalfd/timerfd open flags: O_CLOEXEC | O_NONBLOCK.
pub const FD_VALID: u32 = 0x80000 | 0x800;