//! splice(2), x86-64 syscall 275. Linux: https://man7.org/linux/man-pages/man2/splice.2.html
//!
//! Moves bytes between a pipe and a file descriptor. At least one end must
//! be a pipe; pipe->file drains the pipe into the file at its offset,
//! file->pipe fills the pipe from the file at its offset. A missing fd is
//! EBADF, two files EINVAL.

use crate::fs::vfs::{O_NONBLOCK, ReadFile, WriteFile};
use crate::syscall::{errno::*, proc, Args};

pub fn call(args: &Args) -> isize {
    let fd_in = args.a0 as i64;
    let fd_out = args.a2 as i64;
    let len = args.a4 as usize;
    if len == 0 {
        return 0;
    }
    proc::with(|p| -> Result<isize, isize> {
        let u_in = proc::fd_of(p, fd_in)?;
        let u_out = proc::fd_of(p, fd_out)?;
        let in_pipe = p.fds.get(u_in).unwrap().pipe.clone();
        let out_pipe = p.fds.get(u_out).unwrap().pipe.clone();
        if in_pipe.is_none() && out_pipe.is_none() {
            return Err(EINVAL);
        }
        let mut src = alloc::vec![0u8; len];
        let done;
        if let Some(pipe) = in_pipe.clone() {
            // pipe -> out: drain up to len bytes.
            let n = {
                let mut pr = pipe.borrow_mut();
                let n = len.min(pr.buf.len());
                src[..n].copy_from_slice(&pr.buf[..n]);
                pr.buf.drain(..n);
                n
            };
            if n == 0 {
                if p.fds.get(u_in).unwrap().flags & O_NONBLOCK != 0 {
                    return Err(EAGAIN);
                }
                crate::task::yield_now();
                // Retry once the writer has produced something.
                let mut pr = pipe.borrow_mut();
                let n = len.min(pr.buf.len());
                if n == 0 {
                    return Ok(0);
                }
                src[..n].copy_from_slice(&pr.buf[..n]);
                pr.buf.drain(..n);
                done = n;
            } else {
                done = n;
            }
        } else {
            // file -> out: read from the file description.
            let of = p.fds.get_mut(u_in).unwrap();
            match of.read(&mut src[..len]) {
                Ok(0) => return Ok(0),
                Ok(n) => done = n,
                Err(e) => return Err(e),
            }
        }
        if let Some(pipe) = out_pipe.clone() {
            let mut pw = pipe.borrow_mut();
            if pw.readers() == 0 {
                return Err(EPIPE);
            }
            pw.buf.extend_from_slice(&src[..done]);
        } else {
            let of = p.fds.get_mut(u_out).unwrap();
            match of.write(&src[..done]) {
                Ok(_) => {}
                Err(e) => return Err(e),
            }
        }
        Ok(done as isize)
    })
    .unwrap_or_else(|e| -e)
}
