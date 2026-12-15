//! fspick(2), x86-64 syscall 433. Linux: https://man7.org/linux/man-pages/man2/fspick.2.html
//!
//! Picks a mount and returns a config fd. No mount table: an unresolvable
//! path is -ENOENT; a resolvable one is -EINVAL (nothing to pick).

use crate::fs::vfs::resolve;
use crate::syscall::errno::*;
use crate::syscall::{proc, Args};
use crate::uaccess;

pub fn call(args: &Args) -> isize {
    let path = args.a1 as usize;
    let mut buf = [0u8; 256];
    if uaccess::copy_from_user(buf.as_mut_ptr(), path, buf.len()) != 0 {
        return -EFAULT;
    }
    let end = buf.iter().position(|&b| b == 0).unwrap_or(buf.len());
    let name = &buf[..end];
    if name.is_empty() {
        return -EINVAL;
    }
    let root = proc::with(|p| p.root.clone());
    if resolve(&root, &alloc::string::String::from_utf8_lossy(name)).is_none() {
        return -ENOENT;
    }
    -EINVAL
}
