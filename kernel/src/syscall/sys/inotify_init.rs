//! inotify_init(2), x86-64 syscall 253. Linux: https://man7.org/linux/man-pages/man2/inotify_init.2.html
//! inotify_init1(2), syscall 294, adds a flags argument. Both create an
//! inotify instance fd; watch management is inotify_add_watch/rm_watch.

use alloc::vec::Vec;

use crate::fs::vfs::{self, Special, O_CLOEXEC, O_NONBLOCK};
use crate::syscall::{errno::*, proc, Args};

/// The shared body of inotify_init(2) and inotify_init1(2).
pub fn inotify_init(flags: u32) -> isize {
    if flags & !(O_CLOEXEC | O_NONBLOCK) != 0 {
        return -EINVAL;
    }
    let of = vfs::OpenFile::special_of(Special::Inotify { watches: Vec::new(), next_wd: 1 }, flags);
    proc::with(|p| p.fds.insert(of) as isize)
}

pub fn call(_args: &Args) -> isize {
    inotify_init(0)
}
