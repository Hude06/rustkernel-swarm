//! mknod(2), x86-64 syscall 133. Linux: https://man7.org/linux/man-pages/man2/mknod.2.html
//!
//! Creates a special or regular file. See mknodat for the shared logic.

use crate::syscall::sys::mknodat::mknod_at;
use crate::syscall::{proc, Args};

pub fn call(args: &Args) -> isize {
    match mknod_at(proc::AT_FDCWD, args.a0, args.a1 as u32, args.a2 as u64) {
        Ok(()) => 0,
        Err(e) => -e,
    }
}