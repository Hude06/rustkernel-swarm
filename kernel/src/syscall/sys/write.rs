//! write(2), x86-64 syscall 1. Linux: https://man7.org/linux/man-pages/man2/write.2.html
//!
//! Minimal console path: fds 1 and 2 go to the serial console. The full VFS
//! (pipes, files, offsets, partial writes) comes with task `sys-write`; until
//! then this covers what `/init` and the milestone checks need.

use crate::syscall::{errno::EBADF, Args};
use crate::uaccess;

pub fn call(args: &Args) -> isize {
    let fd = args.a0 as i64;
    if fd != 1 && fd != 2 {
        return -EBADF;
    }
    let ptr = args.a1;
    let count = args.a2;
    if count == 0 {
        return 0;
    }
    let mut buf = [0u8; 512];
    let n = count.min(buf.len());
    let r = uaccess::copy_from_user(buf.as_mut_ptr(), ptr, n);
    if r != 0 {
        return r; // -EFAULT
    }
    crate::serial::write_bytes(&buf[..n]);
    n as isize
}
