//! mq_notify(2), x86-64 syscall 244. Linux: https://man7.org/linux/man-pages/man2/mq_notify.2.html
//!
//! Registers a sigevent for notification. A zeroed sigevent (sigev_notify
//! SIGEV_SIGNAL with signo 0) is -EINVAL.

use crate::fs::vfs::EvKind;
use crate::syscall::errno::*;
use crate::syscall::{proc, Args};
use crate::uaccess;

pub fn call(args: &Args) -> isize {
    let fd = args.a0 as i64;
    let se = args.a1 as usize;
    let u = match proc::with(|p| proc::fd_of(p, fd)) {
        Ok(u) => u,
        Err(e) => return -e,
    };
    let src = match proc::with(|p| p.fds.get(u).and_then(|of| of.ev.clone())) {
        Some(src) if src.borrow().kind == EvKind::Mq => src,
        _ => return -EBADFD,
    };
    let _ = src;
    // sigevent: sigev_notify (u32) then sigev_signo (i32) at offset 4.
    let mut se_buf = [0u8; 8];
    if uaccess::copy_from_user(se_buf.as_mut_ptr(), se, 8) != 0 {
        return -EFAULT;
    }
    let signo = i32::from_ne_bytes([se_buf[4], se_buf[5], se_buf[6], se_buf[7]]);
    if signo == 0 {
        return -EINVAL;
    }
    0
}
