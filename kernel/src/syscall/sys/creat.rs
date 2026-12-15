//! creat(2), x86-64 syscall 85. Linux: https://man7.org/linux/man-pages/man3/creat.3.html
//!
//! Equivalent to open(path, O_WRONLY|O_CREAT|O_TRUNC, mode).

use crate::fs::vfs::{O_CREAT, O_TRUNC, O_WRONLY};
use crate::syscall::{proc, Args};

pub fn call(args: &Args) -> isize {
    super::openat::call_at(proc::AT_FDCWD as i64, args.a0, O_WRONLY | O_CREAT | O_TRUNC, args.a1 as u32)
}
