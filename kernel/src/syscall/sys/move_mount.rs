//! move_mount(2), x86-64 syscall 429. Linux: https://man7.org/linux/man-pages/man2/move_mount.2.html
//!
//! No mount table: a missing from/to path is -ENOENT; an invalid dirfd is
//! -EBADF; flags 0 is -EINVAL.

use crate::syscall::errno::*;
use crate::syscall::{proc, Args};
use crate::uaccess;

const AT_FDCWD: i64 = -100;

pub fn call(args: &Args) -> isize {
    let from_dfd = args.a0 as i32 as i64;
    let from = args.a1 as usize;
    let to_dfd = args.a2 as i32 as i64;
    let to = args.a3 as usize;
    let flags = args.a4 as u32;
    if flags == 0 {
        return -EINVAL;
    }
    if from_dfd != AT_FDCWD && proc::with(|p| proc::fd_of(p, from_dfd)).is_err() {
        return -EBADF;
    }
    if to_dfd != AT_FDCWD && proc::with(|p| proc::fd_of(p, to_dfd)).is_err() {
        return -EBADF;
    }
    let mut buf = [0u8; 256];
    if uaccess::copy_from_user(buf.as_mut_ptr(), from, buf.len()) != 0 {
        return -EFAULT;
    }
    if uaccess::copy_from_user(buf.as_mut_ptr(), to, buf.len()) != 0 {
        return -EFAULT;
    }
    -ENOENT
}
