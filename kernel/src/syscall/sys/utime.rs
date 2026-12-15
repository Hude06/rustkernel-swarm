//! utime(2), x86-64 syscall 132. Linux: https://man7.org/linux/man-pages/man2/utime.2.html
//!
//! Set the file's atime/mtime from a struct utimbuf (two timevals). A NULL
//! times pointer stamps the current time.

use crate::syscall::sys::times_common::set_times_utimbuf;
use crate::syscall::{proc, Args};

pub fn call(args: &Args) -> isize {
    match set_times_utimbuf(proc::AT_FDCWD, args.a0, args.a1) {
        Ok(()) => 0,
        Err(e) => -e,
    }
}