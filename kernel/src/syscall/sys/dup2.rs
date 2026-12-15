//! dup2(2), x86-64 syscall 33. Linux: https://man7.org/linux/man-pages/man2/dup2.2.html
//! Duplicates fd onto newfd, closing newfd first if it was open.

use crate::syscall::{errno::EBADF, proc, Args};

pub fn call(args: &Args) -> isize {
    let old = args.a0 as i32 as i64;
    let new = args.a1 as i64;
    if new < 0 || new >= 1024 {
        return -EBADF;
    }
    if old == new {
        // Linux still validates oldfd, then returns newfd.
        return proc::with(|p| -> Result<isize, isize> {
            proc::fd_of(p, old)?;
            Ok(new as isize)
        })
        .unwrap_or_else(|e: isize| -e);
    }
    proc::with(|p| -> Result<isize, isize> {
        let u = proc::fd_of(p, old)?;
        let mut of = p.fds.get(u).unwrap().clone_of();
        of.flags &= !crate::fs::vfs::O_CLOEXEC; // FD_CLOEXEC is per fd: a dup starts without it
        let nu = proc::fd_of(p, new).unwrap_or(new as u32);
        p.fds.close(nu);
        p.fds.insert_at(nu, of);
        Ok(new as isize)
    })
    .unwrap_or_else(|e: isize| -e)
}