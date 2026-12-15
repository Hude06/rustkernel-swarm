//! pidfd_getfd(2), x86-64 syscall 438. Linux: https://man7.org/linux/man-pages/man2/pidfd_getfd.2.html
//!
//! Duplicates a fd of the process behind a pidfd into this process. The
//! target fd must exist here (the process is the caller); an unknown target
//! is -EBADF.

use crate::fs::vfs::EvKind;
use crate::syscall::errno::*;
use crate::syscall::{proc, Args};

pub fn call(args: &Args) -> isize {
    let fd = args.a0 as i64;
    let target = args.a1 as i64;
    let u = match proc::with(|p| proc::fd_of(p, fd)) {
        Ok(u) => u,
        Err(e) => return -e,
    };
    match proc::with(|p| p.fds.get(u).and_then(|of| of.ev.clone())) {
        Some(src) if src.borrow().kind == EvKind::Pidfd => {}
        // Linux's pidfd_getfd reports a non-pidfd as EBADF, not EBADFD.
        _ => return -EBADF,
    }
    let tu = match proc::with(|p| proc::fd_of(p, target)) {
        Ok(u) => u,
        Err(e) => return -e,
    };
    let of = proc::with(|p| p.fds.get(tu).map(|of| of.clone_of()));
    match of {
        Some(of) => proc::with(|p| p.fds.insert(of) as isize),
        None => -EBADF,
    }
}
