//! lchown(2), x86-64 syscall 94. Linux: https://man7.org/linux/man-pages/man2/lchown.2.html
//!
//! Like chown but never follows the final symlink.

use crate::syscall::sys::chown::chownat;
use crate::syscall::{proc, Args};

pub fn call(args: &Args) -> isize {
    match chownat(proc::AT_FDCWD, args.a0, args.a1 as i64, args.a2 as i64, true) {
        Ok(()) => 0,
        Err(e) => -e,
    }
}