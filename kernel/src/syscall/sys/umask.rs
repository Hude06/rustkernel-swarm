//! umask(2), x86-64 syscall 95. Linux: https://man7.org/linux/man-pages/man2/umask.2.html
//!
//! Sets the file mode creation mask to `mask & 0777` and returns the previous
//! mask. The initial mask is 022, Linux's default.

use crate::proc;
use crate::syscall::Args;

pub fn call(args: &Args) -> isize {
    let m = args.a0 as usize;
    proc::with(|p| {
        let old = p.umask;
        p.umask = m & 0o777;
        old as isize
    })
}