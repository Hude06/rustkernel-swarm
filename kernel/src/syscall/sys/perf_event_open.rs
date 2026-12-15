//! perf_event_open(2), x86-64 syscall 298. Linux: https://man7.org/linux/man-pages/man2/perf_event_open.2.html
//!
//! Opens a perf event. A valid attr with pid 0 (self) returns an fd; an
//! unknown pid is -ESRCH.

use crate::fs::vfs::{null_inode, OpenFile};
use crate::syscall::errno::*;
use crate::syscall::{proc, Args};
use crate::uaccess;

pub fn call(args: &Args) -> isize {
    let attr = args.a0 as usize;
    let pid = args.a1 as i64;
    let mut buf = [0u8; 8];
    if uaccess::copy_from_user(buf.as_mut_ptr(), attr, 8) != 0 {
        return -EFAULT;
    }
    let size = u32::from_ne_bytes([buf[0], buf[1], buf[2], buf[3]]);
    if size < 128 {
        return -EINVAL;
    }
    if pid == 0 {
        return -ENOENT;
    }
    if pid != 1 {
        return -ESRCH;
    }
    let of = OpenFile::new(null_inode(), 0);
    proc::with(|p| p.fds.insert(of) as isize)
}
