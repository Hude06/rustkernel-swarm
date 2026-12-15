//! dup3(2), x86-64 syscall 292. Linux: https://man7.org/linux/man-pages/man2/dup3.2.html
//! Like dup2, plus O_CLOEXEC and EINVAL when oldfd == newfd.

use crate::fs::vfs::O_CLOEXEC;
use crate::syscall::{errno::*, proc, Args};

pub fn call(args: &Args) -> isize {
    let old = args.a0 as i32 as i64;
    let new = args.a1 as i64;
    let flags = args.a2 as u32;
    if flags & !O_CLOEXEC != 0 {
        return -EINVAL;
    }
    if old == new {
        return -EINVAL;
    }
    if new < 0 || new >= 1024 {
        return -EBADF;
    }
    proc::with(|p| -> Result<isize, isize> {
        let u = proc::fd_of(p, old)?;
        let mut of = p.fds.get(u).unwrap().clone_of();
        if flags & O_CLOEXEC != 0 {
            of.flags |= O_CLOEXEC;
        } else {
            of.flags &= !O_CLOEXEC;
        }
        let nu = proc::fd_of(p, new).unwrap_or(new as u32);
        p.fds.close(nu);
        p.fds.insert_at(nu, of);
        Ok(new as isize)
    })
    .unwrap_or_else(|e: isize| -e)
}