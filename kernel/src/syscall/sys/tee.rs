//! tee(2), x86-64 syscall 276. Linux: https://man7.org/linux/man-pages/man2/tee.2.html
//!
//! Duplicates up to `len` bytes from one pipe to another without consuming
//! the input. Both ends must be pipes.

use crate::fs::vfs::{ReadFile, WriteFile};
use crate::syscall::{errno::*, proc, Args};

pub fn call(args: &Args) -> isize {
    let fd_in = args.a0 as i32 as i64;
    let fd_out = args.a1 as i32 as i64;
    let len = args.a2;
    if len < 0 {
        return -EINVAL;
    }
    if len == 0 {
        return 0;
    }
    proc::with(|p| -> Result<isize, isize> {
        let iu = match proc::fd_of(p, fd_in) {
            Ok(u) => u,
            Err(e) => return Err(e),
        };
        let ou = match proc::fd_of(p, fd_out) {
            Ok(u) => u,
            Err(e) => return Err(e),
        };
        if p.fds.get(iu).unwrap().pipe.is_none() || p.fds.get(ou).unwrap().pipe.is_none() {
            return Err(EINVAL);
        }
        let mut buf = alloc::vec![0u8; len.min(1 << 20) as usize];
        let n = {
            let inf = p.fds.get_mut(iu).unwrap();
            match inf.read(&mut buf) {
                Ok(0) => 0,
                Ok(k) => k,
                Err(e) => return Err(e),
            }
        };
        if n == 0 {
            return Ok(0);
        }
        // tee does not consume: put the bytes back at the front of the pipe.
        {
            let inf = p.fds.get_mut(iu).unwrap();
            if let Some(pipe) = inf.pipe.clone() {
                let mut pr = pipe.borrow_mut();
                for (i, b) in buf[..n].iter().rev().enumerate() {
                    pr.buf.insert(i, *b);
                }
            }
        }
        let outf = p.fds.get_mut(ou).unwrap();
        match outf.write(&buf[..n]) {
            Ok(k) => Ok(k as isize),
            Err(e) => Err(e),
        }
    })
    .unwrap_or_else(|e: isize| -e)
}