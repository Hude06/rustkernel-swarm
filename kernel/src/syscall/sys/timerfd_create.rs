//! timerfd_create(2), x86-64 syscall 283. Linux: https://man7.org/linux/man-pages/man2/timerfd_create.2.html

use crate::fs::vfs::{EvKind, O_CLOEXEC, O_NONBLOCK};
use crate::syscall::{errno::*, proc, Args};

/// TFD_CLOEXEC | TFD_NONBLOCK.
pub const TFD_VALID: u32 = 0x80000 | 0x800;

pub fn call(args: &Args) -> isize {
    let clock = args.a0 as i64;
    let flags = args.a1 as u32;
    if flags & !TFD_VALID != 0 {
        return -EINVAL;
    }
    // Linux rejects clock ids its clock lookup does not know (0..=10 on 6.12).
    if clock < 0 || clock > 10 {
        return -EINVAL;
    }
    let of = crate::fs::vfs::OpenFile::new_event(EvKind::Timer, flags & (O_NONBLOCK | O_CLOEXEC), 0, false, 0);
    proc::with(|p| p.fds.insert(of) as isize)
}
