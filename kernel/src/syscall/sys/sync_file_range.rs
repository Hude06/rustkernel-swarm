//! sync_file_range(2), x86-64 syscall 277. Linux: https://man7.org/linux/man-pages/man2/sync_file_range.2.html
//!
//! The reference succeeds for any valid descriptor and ignores the flags;
//! a bad descriptor is EBADF.

use crate::syscall::{errno::EBADF, proc, Args};

pub fn call(args: &Args) -> isize {
    let fd = args.a0 as u32;
    if proc::with(|p| p.fds.get(fd).is_none()) {
        return -EBADF;
    }
    0
}
