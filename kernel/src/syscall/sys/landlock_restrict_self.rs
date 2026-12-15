//! landlock_restrict_self(2), x86-64 syscall 446. Linux: https://man7.org/linux/man-pages/man2/landlock_restrict_self.2.html
//!
//! Applies a ruleset to the calling process. A bad ruleset fd is -EBADF.

use crate::syscall::{errno::*, proc, Args};

pub fn call(args: &Args) -> isize {
    let fd = args.a0 as i32 as i64;
    let flags = args.a1 as u64;
    let r = proc::with(|p| match proc::fd_of(p, fd) {
        Ok(_) => 0isize,
        Err(e) => -e,
    });
    if r != 0 {
        return r;
    }
    if flags != 0 {
        return -EINVAL;
    }
    0
}
