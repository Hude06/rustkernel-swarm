//! sync_file_range(2), x86-64 syscall 277. Linux: https://man7.org/linux/man-pages/man2/sync_file_range.2.html
//!
//! Syncs a range of a file. The reference kernel does not validate the flags
//! (flag 4 still succeeds) and only checks the fd: EBADF when missing, 0
//! otherwise. There is no writeback cache yet.

use crate::syscall::{errno::*, proc, Args};

pub fn call(args: &Args) -> isize {
    let fd = args.a0 as i64;
    proc::with(|p| match proc::fd_of(p, fd) {
        Ok(_) => 0,
        Err(e) => -e,
    })
}
