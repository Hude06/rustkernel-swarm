//! io_uring_setup(2), x86-64 syscall 425. Linux: https://man7.org/linux/man-pages/man2/io_uring_setup.2.html
//!
//! Creates an io_uring ring and returns its fd. entries 0 is -EINVAL. The
//! ring has no real submission/completion queues yet, so enter/register are
//! no-ops.

use crate::fs::vfs::{null_inode, OpenFile};
use crate::syscall::errno::*;
use crate::syscall::{proc, Args};
use crate::uaccess;

pub fn call(args: &Args) -> isize {
    let entries = args.a0 as u32;
    let params = args.a1 as usize;
    if entries == 0 {
        return -EINVAL;
    }
    // Read the params struct so a bad pointer is EFAULT (Linux copies it).
    let mut buf = [0u8; 120];
    if uaccess::copy_from_user(buf.as_mut_ptr(), params, buf.len()) != 0 {
        return -EFAULT;
    }
    let of = OpenFile::new(null_inode(), 0);
    proc::with(|p| p.fds.insert(of) as isize)
}
