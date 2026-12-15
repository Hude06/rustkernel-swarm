//! pipe(2), x86-64 syscall 22. Linux: https://man7.org/linux/man-pages/man2/pipe.2.html
//!
//! `pipe(fds)` is `pipe2(fds, 0)`, as in Linux (fs/pipe.c).

use crate::syscall::Args;

pub fn call(args: &Args) -> isize {
    super::pipe2::call(&Args { a1: 0, ..*args })
}
