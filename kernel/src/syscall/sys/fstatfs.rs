//! fstatfs(2), x86-64 syscall 138. Linux: https://man7.org/linux/man-pages/man2/statfs.2.html
//!
//! Like statfs but on an open file descriptor; the filesystem answer is the
//! same fixed values. A bad descriptor is EBADF.

use crate::syscall::{errno::*, proc, Args};
use crate::uaccess;
use super::statfs::fill_statfs;

pub fn call(args: &Args) -> isize {
    let fd = args.a0 as u32;
    let sb_ptr = args.a1;
    if proc::with(|p| p.fds.get(fd).is_none()) {
        return -EBADF;
    }
    let mut sb = [0u8; 128];
    fill_statfs(&mut sb);
    let w = uaccess::copy_to_user(sb_ptr, sb.as_ptr(), 128);
    if w != 0 {
        return -w;
    }
    0
}
