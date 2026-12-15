//! pidfd_send_signal(2), x86-64 syscall 424. Linux: https://man7.org/linux/man-pages/man2/pidfd_send_signal.2.html
//!
//! Sends a signal to the process a pidfd refers to. Signal 0 is a validity
//! check only; the kernel is single-threaded and delivers nothing, so a
//! valid call returns 0. A non-pidfd fd is -EBADF, an out-of-range signal
//! -EINVAL.

use crate::syscall::{errno::*, proc, Args};

pub fn call(args: &Args) -> isize {
    let fd = args.a0 as i32 as i64;
    let sig = args.a1 as i32;
    proc::with(|p| -> Result<isize, isize> {
        let u = match proc::fd_of(p, fd) {
            Ok(u) => u,
            Err(e) => return Err(e),
        };
        if p.fds.get(u).unwrap().pidfd.is_none() {
            return Err(EBADF);
        }
        if sig < 0 || sig > 64 {
            return Err(EINVAL);
        }
        Ok(0)
    })
    .unwrap_or_else(|e: isize| -e)
}