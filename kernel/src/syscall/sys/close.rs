//! close(2), x86-64 syscall 3. Linux: https://man7.org/linux/man-pages/man2/close.2.html

use crate::syscall::{errno::EBADF, proc, Args};

pub fn call(args: &Args) -> isize {
    let fd = args.a0 as i32 as i64;
    proc::with(|p| -> Result<isize, isize> {
        let u = proc::fd_of(p, fd)?;
        // A socket fd close drops its binding and tells its peer (EOF/EPIPE),
        // as Linux does when the last reference goes.
        if let Some(sk) = p.fds.get(u).and_then(|of| of.sock.clone()) {
            crate::fs::socket::close_sock(&sk);
        }
        p.fds.close(u);
        Ok(0)
    })
    .unwrap_or_else(|e: isize| -e)
}