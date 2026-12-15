//! mq_timedreceive(2), x86-64 syscall 243. Linux: https://man7.org/linux/man-pages/man3/mq_timedreceive.3.html
//!
//! Takes the oldest message off the queue. The kernel is single-threaded and
//! never blocks, so an empty queue is -EAGAIN rather than a wait. A non-mq
//! fd is -EBADF.

use crate::syscall::{errno::*, proc, Args};
use crate::uaccess;

pub fn call(args: &Args) -> isize {
    let fd = args.a0 as i32 as i64;
    let msg = args.a1 as usize;
    let msg_len = args.a2 as usize;
    proc::with(|p| -> Result<isize, isize> {
        let u = match proc::fd_of(p, fd) {
            Ok(u) => u,
            Err(e) => return Err(e),
        };
        let idx = match p.fds.get(u).unwrap().mq {
            Some(i) => i,
            None => return Err(EBADF),
        };
        let q = super::mq_common::get(idx);
        if q.msgs.is_empty() {
            return Err(EAGAIN);
        }
        let m = q.msgs.remove(0);
        let n = m.len().min(msg_len);
        if n > 0 && uaccess::copy_to_user(msg, m.as_ptr(), n) != 0 {
            return Err(EFAULT);
        }
        Ok(n as isize)
    })
    .unwrap_or_else(|e: isize| -e)
}