//! fchownat(2), x86-64 syscall 260. Linux: https://man7.org/linux/man-pages/man2/fchownat.2.html
//!
//! chown relative to a dirfd. AT_SYMLINK_NOFOLLOW is honoured; AT_REMOVEDIR
//! is EINVAL (Linux refuses it for fchownat). `uid`/`gid` of -1 leave that
//! field alone.

use crate::syscall::sys::chown::chownat;
use crate::syscall::{errno::*, proc, Args};

const AT_SYMLINK_NOFOLLOW: u64 = 0x100;
const AT_REMOVEDIR: u64 = 0x200;

pub fn call(args: &Args) -> isize {
    let dirfd = args.a0 as i32 as i64;
    let flags = args.a4 as u64;
    if flags & AT_REMOVEDIR != 0 {
        return -EINVAL;
    }
    let nofollow = flags & AT_SYMLINK_NOFOLLOW != 0;
    match chownat(dirfd, args.a1, args.a2 as i64, args.a3 as i64, nofollow) {
        Ok(()) => 0,
        Err(e) => -e,
    }
}