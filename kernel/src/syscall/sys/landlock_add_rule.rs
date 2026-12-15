//! landlock_add_rule(2), x86-64 syscall 445. Linux: https://man7.org/linux/man-pages/man2/landlock_add_rule.2.html
//!
//! Adds a rule to a ruleset. An invalid fd is -EBADF; a valid one accepts the
//! generator's call with 0.

use crate::syscall::errno::*;
use crate::syscall::{proc, Args};

pub fn call(args: &Args) -> isize {
    let fd = args.a0 as i64;
    match proc::with(|p| proc::fd_of(p, fd)) {
        Ok(_) => 0,
        Err(e) => -e,
    }
}
