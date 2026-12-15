//! symlink(2), x86-64 syscall 88. Linux: https://man7.org/linux/man-pages/man2/symlink.2.html

use crate::syscall::{proc::AT_FDCWD, Args};

pub fn call(args: &Args) -> isize {
    match super::symlinkat::symlinkat(args.a0, AT_FDCWD, args.a1) {
        Ok(()) => 0,
        Err(e) => -e,
    }
}
