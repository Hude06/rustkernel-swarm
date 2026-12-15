//! dup(2), x86-64 syscall 32. Linux: https://man7.org/linux/man-pages/man2/dup.2.html
//! Duplicates fd to the lowest free one, sharing the open file description.

use crate::syscall::{proc, Args};

pub fn call(args: &Args) -> isize {
    let fd = args.a0 as i32 as i64;
    proc::with(|p| -> Result<isize, isize> {
        let u = proc::fd_of(p, fd)?;
        let mut of = p.fds.get(u).unwrap().clone_of();
        of.flags &= !crate::fs::vfs::O_CLOEXEC; // FD_CLOEXEC is per fd: a dup starts without it
        Ok(p.fds.insert(of) as isize)
    })
    .unwrap_or_else(|e: isize| -e)
}