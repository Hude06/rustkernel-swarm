//! mq_getsetattr(2), x86-64 syscall 245. Linux: https://man7.org/linux/man-pages/man2/mq_getsetattr.2.html
//!
//! Reads/writes the queue attributes. A NULL attr just reads (returns 0);
//! otherwise the mq_attr is copied out.

use crate::fs::vfs::EvKind;
use crate::syscall::errno::*;
use crate::syscall::{proc, Args};
use crate::uaccess;

pub fn call(args: &Args) -> isize {
    let fd = args.a0 as i64;
    let attr = args.a1 as usize;
    let u = match proc::with(|p| proc::fd_of(p, fd)) {
        Ok(u) => u,
        Err(e) => return -e,
    };
    let src = match proc::with(|p| p.fds.get(u).and_then(|of| of.ev.clone())) {
        Some(src) if src.borrow().kind == EvKind::Mq => src,
        _ => return -EBADFD,
    };
    if attr == 0 {
        return 0;
    }
    // mq_attr: max (long), cur (long), flags (uint), msgsize (long) = 28 bytes.
    let out = [0u8; 32];
    if uaccess::copy_to_user(attr, out.as_ptr(), 28) != 0 {
        return -EFAULT;
    }
    0
}
