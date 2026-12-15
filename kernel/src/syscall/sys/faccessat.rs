//! faccessat(2), x86-64 syscall 269. Linux: https://man7.org/linux/man-pages/man2/access.2.html
//!
//! The original syscall has no flags argument: it is `faccessat2(dirfd, path, mode, 0)`.

use crate::syscall::Args;

pub fn call(args: &Args) -> isize {
    super::faccessat2::access_at(args.a0 as i32 as i64, args.a1, args.a2 as u32, 0)
}
