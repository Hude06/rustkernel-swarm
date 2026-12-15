//! fanotify_init(2), x86-64 syscall 300. Linux: https://man7.org/linux/man-pages/man2/fanotify_init.2.html
//!
//! Creates a fanotify instance fd. The flag and event masks accepted here
//! are the ones the reference kernel accepts (probed empirically: flags
//! 0x7ff | 0x2000, events 0x3 | 0x400 | 0x800 | 0x1000 | 0x8000 | 0x40000 |
//! 0x80000 | 0x100000); anything else is EINVAL. Mark management is
//! fanotify_mark(2).

use crate::fs::vfs::{self, Special, O_CLOEXEC, O_NONBLOCK};
use crate::syscall::{errno::*, proc, Args};

/// Flags fanotify_init accepts (reference-kernel set).
pub const FAN_INIT_FLAGS: u32 = 0x7ff | 0x2000;
/// Event mask fanotify_init accepts (reference-kernel set).
pub const FAN_INIT_EVENTS: u32 = 0x3 | 0x400 | 0x800 | 0x1000 | 0x8000 | 0x40000 | 0x80000 | 0x100000;

pub fn call(args: &Args) -> isize {
    let flags = args.a0 as u32;
    let events = args.a1 as u32;
    if flags & !FAN_INIT_FLAGS != 0 {
        return -EINVAL;
    }
    if events & !FAN_INIT_EVENTS != 0 {
        return -EINVAL;
    }
    let of = vfs::OpenFile::special_of(Special::Fanotify { flags, events }, flags & (O_CLOEXEC | O_NONBLOCK));
    proc::with(|p| p.fds.insert(of) as isize)
}
