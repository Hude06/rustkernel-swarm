//! close(2), x86-64 syscall 3. Linux: https://man7.org/linux/man-pages/man2/close.2.html

use crate::syscall::{errno::EBADF, proc, Args};

pub fn call(args: &Args) -> isize {
    let fd = args.a0 as i32 as i64;
    proc::with(|p| -> Result<isize, isize> {
        let u = proc::fd_of(p, fd)?;
        // A socket fd close drops its binding and, when it was the last
        // reference (no fork child or dup keeps it open), tells the peer:
        // its reads drain to EOF and its writes get EPIPE, as Linux does.
        if let Some(sk) = p.fds.get(u).and_then(|of| of.sock.clone()) {
            let last = {
                let mut s = sk.borrow_mut();
                s.refs = s.refs.saturating_sub(1);
                s.refs == 0
            };
            if last {
                crate::fs::socket::close_sock(&sk);
            }
        }
        p.fds.close(u);
        Ok(0)
    })
    .unwrap_or_else(|e: isize| -e)
}