//! access(2), x86-64 syscall 21. Linux: https://man7.org/linux/man-pages/man2/access.2.html
//!
//! `access(path, mode)` is `faccessat(AT_FDCWD, path, mode)`.

use crate::syscall::{proc::AT_FDCWD, Args};

pub fn call(args: &Args) -> isize {
    super::faccessat2::access_at(AT_FDCWD, args.a0, args.a1 as u32, 0)
}
