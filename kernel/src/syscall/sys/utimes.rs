//! utimes(2), x86-64 syscall 235. Linux: https://man7.org/linux/man-pages/man2/utimes.2.html
//!
//! Set the file's atime/mtime from two timevals (actime, modtime). A NULL
//! timeval pointer stamps the current time.

use crate::syscall::sys::times_common::set_times;
use crate::syscall::{proc, Args};

pub fn call(args: &Args) -> isize {
    match set_times(proc::AT_FDCWD, args.a0, args.a1, false) {
        Ok(()) => 0,
        Err(e) => -e,
    }
}