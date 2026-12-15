//! inotify_init1(2), x86-64 syscall 294. Linux: https://man7.org/linux/man-pages/man2/inotify_init1.2.html

use crate::fs::vfs::{EvKind, O_CLOEXEC, O_NONBLOCK};
use crate::syscall::{errno::*, proc, Args};

/// IN_CLOEXEC | IN_NONBLOCK.
pub const IN_VALID: u32 = 0x80000 | 0x800;

pub fn call(args: &Args) -> isize {
    inotify_init1(args.a0 as u32)
}

pub fn inotify_init1(flags: u32) -> isize {
    if flags & !IN_VALID != 0 {
        return -EINVAL;
    }
    let of = crate::fs::vfs::OpenFile::new_event(EvKind::Inotify, flags & (O_NONBLOCK | O_CLOEXEC), 0, false, 0);
    proc::with(|p| p.fds.insert(of) as isize)
}
