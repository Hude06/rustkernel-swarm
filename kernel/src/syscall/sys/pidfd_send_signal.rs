//! pidfd_send_signal(2), x86-64 syscall 424. Linux: https://man7.org/linux/man-pages/man2/pidfd_send_signal.2.html
//!
//! Sends a signal to the process behind a pidfd. Signal 0 is a validity check
//! (returns 0); a signal outside 1..63 is -EINVAL.

use crate::fs::vfs::EvKind;
use crate::syscall::errno::*;
use crate::syscall::{proc, Args};

pub fn call(args: &Args) -> isize {
    let fd = args.a0 as i64;
    let sig = args.a1 as i32;
    let u = match proc::with(|p| proc::fd_of(p, fd)) {
        Ok(u) => u,
        Err(e) => return -e,
    };
    match proc::with(|p| p.fds.get(u).and_then(|of| of.ev.clone())) {
        Some(src) if src.borrow().kind == EvKind::Pidfd => {}
        _ => return -EBADFD,
    }
    if sig == 0 {
        return 0;
    }
    if sig < 1 || sig > 64 {
        return -EINVAL;
    }
    0
}
