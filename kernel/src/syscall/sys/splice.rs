//! splice(2), x86-64 syscall 275. Linux: https://man7.org/linux/man-pages/man2/splice.2.html
//!
//! Moves up to `len` bytes between a pipe and a file (or pipe to pipe). A
//! NULL offset pointer means "use the current file offset"; a negative one is
//! -EINVAL. The kernel is single-threaded, so a pipe that would block simply
//! moves what is available.

use crate::fs::vfs::{ReadFile, WriteFile};
use crate::syscall::{errno::*, proc, Args};
use crate::uaccess;

/// Read the offset pointer: NULL -> None (use file offset), else the i64.
fn off_of(ptr: usize) -> Result<Option<i64>, isize> {
    if ptr == 0 {
        return Ok(None);
    }
    let mut v = [0u8; 8];
    if uaccess::copy_from_user(v.as_mut_ptr(), ptr, 8) != 0 {
        return Err(EFAULT);
    }
    Ok(Some(i64::from_ne_bytes(v)))
}

pub fn call(args: &Args) -> isize {
    let fd_in = args.a0 as i32 as i64;
    let off_in = args.a1;
    let fd_out = args.a2 as i32 as i64;
    let off_out = args.a3;
    let len = args.a4;
    if len < 0 {
        return -EINVAL;
    }
    if len == 0 {
        return 0;
    }
    let off_in = match off_of(off_in) {
        Ok(v) => v,
        Err(e) => return -e,
    };
    let off_out = match off_of(off_out) {
        Ok(v) => v,
        Err(e) => return -e,
    };
    proc::with(|p| -> Result<isize, isize> {
        let iu = match proc::fd_of(p, fd_in) {
            Ok(u) => u,
            Err(e) => return Err(e),
        };
        let ou = match proc::fd_of(p, fd_out) {
            Ok(u) => u,
            Err(e) => return Err(e),
        };
        let in_pipe = p.fds.get(iu).unwrap().pipe.is_some();
        let out_pipe = p.fds.get(ou).unwrap().pipe.is_some();
        if !in_pipe && !out_pipe {
            // Neither end is a pipe: Linux requires at least one.
            return Err(EINVAL);
        }
        let mut buf = alloc::vec![0u8; len.min(1 << 20) as usize];
        let n = {
            let inf = p.fds.get_mut(iu).unwrap();
            if !in_pipe {
                if let Some(o) = off_in {
                    if o < 0 {
                        return Err(EINVAL);
                    }
                    inf.offset = o as usize;
                }
            }
            match inf.read(&mut buf) {
                Ok(0) => 0,
                Ok(k) => k,
                Err(e) => return Err(e),
            }
        };
        if n == 0 {
            return Ok(0);
        }
        let outf = p.fds.get_mut(ou).unwrap();
        if !out_pipe {
            if let Some(o) = off_out {
                if o < 0 {
                    return Err(EINVAL);
                }
                outf.offset = o as usize;
            }
        }
        match outf.write(&buf[..n]) {
            Ok(k) => Ok(k as isize),
            Err(e) => Err(e),
        }
    })
    .unwrap_or_else(|e: isize| -e)
}