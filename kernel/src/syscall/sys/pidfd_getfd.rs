//! pidfd_getfd(2), x86-64 syscall 438. Linux: https://man7.org/linux/man-pages/man2/pidfd_getfd.2.html
//!
//! Duplicates a fd from the process a pidfd refers to into the caller. The
//! only process here is the caller itself, so this is a plain dup; a bad
//! target fd or a non-pidfd argument is -EBADF.

use crate::syscall::{errno::*, proc, Args};

pub fn call(args: &Args) -> isize {
    let pidfd = args.a0 as i32 as i64;
    let target = args.a1 as i32 as i64;
    proc::with(|p| -> Result<isize, isize> {
        let u = match proc::fd_of(p, pidfd) {
            Ok(u) => u,
            Err(e) => return Err(e),
        };
        if p.fds.get(u).unwrap().pidfd.is_none() {
            return Err(EBADF);
        }
        let tu = match proc::fd_of(p, target) {
            Ok(u) => u,
            Err(e) => return Err(e),
        };
        let of = p.fds.get(tu).unwrap().clone_of();
        Ok(p.fds.insert(of) as isize)
    })
    .unwrap_or_else(|e: isize| -e)
}