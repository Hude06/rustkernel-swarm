//! execveat(2), x86-64 syscall 322. Linux: https://man7.org/linux/man-pages/man2/execveat.2.html
//!
//! execve resolved against a directory fd, with AT_EMPTY_PATH to exec the fd
//! itself; see `crate::task::execveat`.

use crate::syscall::Args;

pub fn call(args: &Args) -> isize {
    crate::task::execveat(args.a0 as i64, args.a1, args.a2, args.a3, args.a4 as u32)
}
