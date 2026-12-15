//! mq_timedsend(2), x86-64 syscall 242. Linux: https://man7.org/linux/man-pages/man3/mq_timedsend.3.html
//!
//! Appends a message to the queue. The kernel is single-threaded and never
//! blocks, so the timeout is not acted on. A non-mq fd is -EBADF.

use crate::syscall::{errno::*, proc, Args};
use crate::uaccess;

pub fn call(args: &Args) -> isize {
    let fd = args.a0 as i32 as i64;
    let msg = args.a1 as usize;
    let msg_len = args.a2 as usize;
    if msg == 0 && msg_len > 0 {
        return -EFAULT;
    }
    proc::with(|p| -> Result<isize, isize> {
        let u = match proc::fd_of(p, fd) {
            Ok(u) => u,
            Err(e) => return Err(e),
        };
        let idx = match p.fds.get(u).unwrap().mq {
            Some(i) => i,
            None => return Err(EBADF),
        };
        let mut buf = alloc::vec![0u8; msg_len];
        if msg_len > 0 && uaccess::copy_from_user(buf.as_mut_ptr(), msg, msg_len) != 0 {
            return Err(EFAULT);
        }
        super::mq_common::get(idx).msgs.push(buf);
        Ok(msg_len as isize)
    })
    .unwrap_or_else(|e: isize| -e)
}