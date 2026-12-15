//! fstatfs(2), x86-64 syscall 145. Linux: https://man7.org/linux/man-pages/man2/fstatfs.2.html
//!
//! statfs by fd. An invalid fd yields EBADF. See statfs_common for the values.

use crate::syscall::sys::statfs_common::fstatfs_fd;
use crate::syscall::Args;

pub fn call(args: &Args) -> isize {
    let fd = args.a0 as i32 as i64;
    match fstatfs_fd(fd, args.a1) {
        Ok(()) => 0,
        Err(e) => -e,
    }
}