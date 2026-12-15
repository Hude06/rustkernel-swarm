//! mknod(2), x86-64 syscall 133. Linux: https://man7.org/linux/man-pages/man2/mknod.2.html
//!
//! Equivalent to mknodat(AT_FDCWD, path, mode, dev).

use crate::syscall::Args;

pub fn call(args: &Args) -> isize {
    super::mknodat::call_at(crate::syscall::proc::AT_FDCWD as i64, args.a0, args.a1 as u32, args.a2 as u32)
}
