//! mq_timedreceive(2), x86-64 syscall 243. Linux: https://man7.org/linux/man-pages/man2/mq_timedreceive.2.html
//!
//! Receives the oldest message. An empty queue with O_NONBLOCK is -EAGAIN;
//! the kernel never blocks, so the timeout is not waited on.

use crate::fs::vfs::EvKind;
use crate::syscall::errno::*;
use crate::syscall::{proc, Args};
use crate::uaccess;

pub fn call(args: &Args) -> isize {
    let fd = args.a0 as i64;
    let buf = args.a1 as usize;
    let len = args.a2 as usize;
    let u = match proc::with(|p| proc::fd_of(p, fd)) {
        Ok(u) => u,
        Err(e) => return -e,
    };
    let src = match proc::with(|p| p.fds.get(u).and_then(|of| of.ev.clone())) {
        Some(src) if src.borrow().kind == EvKind::Mq => src,
        _ => return -EBADFD,
    };
    let text = match src.borrow_mut().msgs.first().map(|(_, t)| t.clone()) {
        Some(t) => {
            src.borrow_mut().msgs.remove(0);
            t
        }
        None => return -EAGAIN,
    };
    let n = len.min(text.len());
    if uaccess::copy_to_user(buf, text.as_ptr(), n) != 0 {
        return -EFAULT;
    }
    n as isize
}
