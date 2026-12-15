//! fsopen(2), x86-64 syscall 430. Linux: https://man7.org/linux/man-pages/man2/fsopen.2.html
//!
//! Opens a filesystem configuration fd. "tmpfs" is accepted; an unknown
//! filesystem name is -ENOENT.

use crate::fs::vfs::{null_inode, OpenFile};
use crate::syscall::errno::*;
use crate::syscall::{proc, Args};
use crate::uaccess;

pub fn call(args: &Args) -> isize {
    let fs = args.a0 as usize;
    let mut buf = [0u8; 64];
    if uaccess::copy_from_user(buf.as_mut_ptr(), fs, buf.len()) != 0 {
        return -EFAULT;
    }
    let end = buf.iter().position(|&b| b == 0).unwrap_or(buf.len());
    let name = &buf[..end];
    if name != b"tmpfs" {
        return -ENODEV;
    }
    let of = OpenFile::new(null_inode(), 0);
    proc::with(|p| p.fds.insert(of) as isize)
}
