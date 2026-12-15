//! futimesat(2), x86-64 syscall 261. Linux: https://man7.org/linux/man-pages/man2/futimesat.2.html
//!
//! Set the file's times relative to a dirfd, from two timevals (actime,
//! modtime). A NULL timeval pointer stamps the current time.

use crate::syscall::sys::times_common::set_times;
use crate::syscall::{proc, Args};

pub fn call(args: &Args) -> isize {
    let dirfd = args.a0 as i32 as i64;
    match set_times(dirfd, args.a1, args.a2, false) {
        Ok(()) => 0,
        Err(e) => -e,
    }
}