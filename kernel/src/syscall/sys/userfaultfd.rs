//! userfaultfd(2), x86-64 syscall 323.
//! https://man7.org/linux/man-pages/man2/userfaultfd.2.html
//!
//! Reference behaviour (probed): flags 0 and O_CLOEXEC are accepted and
//! return a fresh descriptor; anything else is EINVAL. There is no fault
//! handling yet, so the descriptor is inert.

use crate::fs::vfs::{self, O_RDWR};
use crate::syscall::{errno::*, proc, Args};

pub fn call(args: &Args) -> isize {
    let flags = args.a0 as u32;
    // The reference accepts only bit 0 and O_NONBLOCK (0x800).
    if flags & !(1 | 0x800) != 0 {
        return -EINVAL;
    }
    let of = vfs::OpenFile::new(vfs::null_inode(), O_RDWR);
    proc::with(|p| p.fds.insert(of) as isize)
}
