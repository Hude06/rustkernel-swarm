//! tee(2), x86-64 syscall 276. Linux: https://man7.org/linux/man-pages/man2/tee.2.html
//!
//! Copies bytes from one pipe to another without consuming the input. Both
//! ends must be pipes; a missing fd is EBADF, a non-pipe end EINVAL.

use crate::syscall::{errno::*, proc, Args};

pub fn call(args: &Args) -> isize {
    let fd_in = args.a0 as i64;
    let fd_out = args.a2 as i64;
    let len = args.a3 as usize;
    proc::with(|p| -> Result<isize, isize> {
        let u_in = proc::fd_of(p, fd_in)?;
        let u_out = proc::fd_of(p, fd_out)?;
        let in_pipe = p.fds.get(u_in).unwrap().pipe.clone().ok_or(EINVAL)?;
        let out_pipe = p.fds.get(u_out).unwrap().pipe.clone().ok_or(EINVAL)?;
        let mut src = alloc::vec![0u8; len];
        let n = {
            let mut pr = in_pipe.borrow_mut();
            let n = len.min(pr.buf.len());
            src[..n].copy_from_slice(&pr.buf[..n]);
            n
        };
        if n == 0 {
            return Ok(0);
        }
        let mut pw = out_pipe.borrow_mut();
        if pw.readers() == 0 {
            return Err(EPIPE);
        }
        pw.buf.extend_from_slice(&src[..n]);
        Ok(n as isize)
    })
    .unwrap_or_else(|e| -e)
}
