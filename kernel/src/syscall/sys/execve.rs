//! execve(2), x86-64 syscall 59. Linux: https://man7.org/linux/man-pages/man2/execve.2.html
//!
//! Loads a static ELF (or a `#!` script's interpreter) in place of the
//! running image; see `crate::task::execve`.

use crate::syscall::Args;

pub fn call(args: &Args) -> isize {
    crate::task::execve(args.a0, args.a1, args.a2)
}
