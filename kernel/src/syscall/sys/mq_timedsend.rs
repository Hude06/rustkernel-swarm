//! mq_timedsend(2), x86-64 syscall 242. Linux: https://man7.org/linux/man-pages/man2/mq_timedsend.2.html
//!
//! Appends a message to the queue. The kernel never blocks, so the timeout is
//! not waited on.

use crate::fs::vfs::EvKind;
use crate::syscall::errno::*;
use crate::syscall::{proc, Args};
use crate::uaccess;

pub fn call(args: &Args) -> isize {
    let fd = args.a0 as i64;
    let msg = args.a1 as usize;
    let msgsz = args.a2 as usize;
    let prio = args.a3 as u32;
    let u = match proc::with(|p| proc::fd_of(p, fd)) {
        Ok(u) => u,
        Err(e) => return -e,
    };
    let src = match proc::with(|p| p.fds.get(u).and_then(|of| of.ev.clone())) {
        Some(src) if src.borrow().kind == EvKind::Mq => src,
        _ => return -EBADFD,
    };
    let mut text = alloc::vec![0u8; msgsz];
    if msgsz > 0 && uaccess::copy_from_user(text.as_mut_ptr(), msg, msgsz) != 0 {
        return -EFAULT;
    }
    src.borrow_mut().msgs.push((prio, text));
    0
}
