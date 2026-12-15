//! unlink(2), x86-64 syscall 87. Linux: https://man7.org/linux/man-pages/man2/unlink.2.html

use crate::syscall::{proc::AT_FDCWD, Args};

pub fn call(args: &Args) -> isize {
    match super::unlinkat::unlink(AT_FDCWD, args.a0) {
        Ok(()) => 0,
        Err(e) => -e,
    }
}
