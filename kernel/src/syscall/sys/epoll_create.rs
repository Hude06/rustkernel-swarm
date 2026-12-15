//! epoll_create(2), x86-64 syscall 213. Linux: https://man7.org/linux/man-pages/man2/epoll_create.2.html
//!
//! Creates an epoll instance and returns its fd. The size argument must be
//! positive (EINVAL otherwise); the instance starts empty. Watch management
//! (epoll_ctl/epoll_wait) is separate.

use crate::fs::vfs::{self, O_RDWR};
use crate::syscall::{errno::*, proc, Args};

pub fn call(args: &Args) -> isize {
    let size = args.a0 as i64;
    if size <= 0 {
        return -EINVAL;
    }
    let of = vfs::OpenFile::new(vfs::null_inode(), O_RDWR);
    proc::with(|p| p.fds.insert(of) as isize)
}
