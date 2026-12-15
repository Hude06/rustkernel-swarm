//! statfs(2), x86-64 syscall 144. Linux: https://man7.org/linux/man-pages/man2/statfs.2.html
//!
//! Reports the temporary filesystem every path lives on: TMPFS_MAGIC, 4 KiB
//! blocks, 255-byte names, relative-atime mounts — the values Linux 6.12
//! shows for it. See statfs_common for the shared filler.

use crate::syscall::sys::statfs_common::statfs_at;
use crate::syscall::{proc, Args};

pub fn call(args: &Args) -> isize {
    match statfs_at(proc::AT_FDCWD, args.a0, args.a1) {
        Ok(()) => 0,
        Err(e) => -e,
    }
}