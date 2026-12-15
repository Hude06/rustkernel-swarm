//! memfd_secret(2), x86-64 syscall 447.
//! https://man7.org/linux/man-pages/man2/memfd_secret.2.html
//!
//! Reference behaviour (probed): only flags == 0 is accepted (MFD_CLOEXEC and
//! anything else is EINVAL); the call returns a fresh anonymous descriptor.

use crate::fs::vfs::{self, O_RDWR};
use crate::syscall::{errno::*, proc, Args};

pub fn call(args: &Args) -> isize {
    let flags = args.a0 as u32;
    if flags != 0 {
        return -EINVAL;
    }
    let of = vfs::OpenFile::new(vfs::null_inode(), O_RDWR);
    proc::with(|p| p.fds.insert(of) as isize)
}
