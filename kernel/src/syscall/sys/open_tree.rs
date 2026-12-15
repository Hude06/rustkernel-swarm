//! open_tree(2), x86-64 syscall 428. Linux: https://man7.org/linux/man-pages/man2/open_tree.2.html
//!
//! Returns a detached fd for a mount tree. No mount table: an empty or
//! unresolvable path is -ENOENT; a resolvable path returns a new fd.

use crate::fs::vfs::{null_inode, resolve, OpenFile};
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
        return -ENOENT;
    }
    let root = proc::with(|p| p.root.clone());
    if resolve(&root, &alloc::string::String::from_utf8_lossy(name)).is_none() {
        return -ENOENT;
    }
    let of = OpenFile::new(null_inode(), 0);
    proc::with(|p| p.fds.insert(of) as isize)
}
