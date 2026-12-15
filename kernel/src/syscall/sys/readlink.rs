//! readlink(2), x86-64 syscall 89. Linux: https://man7.org/linux/man-pages/man2/readlink.2.html

use crate::syscall::{proc::AT_FDCWD, Args};

pub fn call(args: &Args) -> isize {
    match super::readlinkat::readlinkat(AT_FDCWD, args.a0, args.a1, args.a2 as i32) {
        Ok(n) => n as isize,
        Err(e) => -e,
    }
}
