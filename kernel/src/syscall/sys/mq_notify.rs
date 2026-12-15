//! mq_notify(2), x86-64 syscall 244. Linux: https://man7.org/linux/man-pages/man3/mq_notify.3.html
//!
//! Registers a signal for queue-not-empty events. The kernel delivers no
//! signals, so the registration only records that one exists; registering
//! twice is -EALREADY, as Linux reports. A non-mq fd is -EBADF.

use crate::syscall::{errno::*, proc, Args};
use crate::uaccess;

pub fn call(args: &Args) -> isize {
    let fd = args.a0 as i32 as i64;
    let se = args.a1 as usize;
    if se != 0 {
        let mut buf = [0u8; 12];
        if uaccess::copy_from_user(buf.as_mut_ptr(), se, 12) != 0 {
            return -EFAULT;
        }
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
        let q = super::mq_common::get(idx);
        if q.notified {
            return Err(EALREADY);
        }
        q.notified = true;
        Ok(0)
    })
    .unwrap_or_else(|e: isize| -e)
}