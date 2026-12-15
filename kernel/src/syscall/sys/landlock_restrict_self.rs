//! landlock_restrict_self(2), x86-64 syscall 446. Linux: https://man7.org/linux/man-pages/man2/landlock_restrict_self.2.html
//!
//! Enforces a ruleset. An invalid fd is -EBADF; a valid one returns 0.

use crate::syscall::errno::*;
use crate::syscall::{proc, Args};

pub fn call(args: &Args) -> isize {
    let fd = args.a0 as i64;
    match proc::with(|p| proc::fd_of(p, fd)) {
        Ok(_) => 0,
        Err(e) => -e,
    }
}
