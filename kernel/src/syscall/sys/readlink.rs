//! readlink(2), x86-64 syscall 89. Linux: https://man7.org/linux/man-pages/man2/readlink.2.html
//!
//! `readlink(path, buf, bufsiz)` is `readlinkat(AT_FDCWD, path, buf, bufsiz)`.

use crate::syscall::{proc::AT_FDCWD, Args};

pub fn call(args: &Args) -> isize {
    super::readlinkat::readlink_at(AT_FDCWD, args.a0, args.a1, args.a2 as i32)
}
