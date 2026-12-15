//! swapoff(2), x86-64 syscall 112? — x86-64 number per table.rs. Linux:
//! https://man7.org/linux/man-pages/man2/swapoff.2.html
//!
//! There is no swap area; a path that does not exist is ENOENT and a bad
//! pointer is EFAULT.

use crate::fs::vfs;
use crate::syscall::at;
use crate::syscall::{proc, Args};

pub fn call(args: &Args) -> isize {
    let path = match at::user_path(args.a0) {
        Ok(p) => p,
        Err(e) => return -e,
    };
    proc::with(|p| {
        let full = match at::abs_path(p, proc::AT_FDCWD, &path) {
            Ok(f) => f,
            Err(e) => return -e,
        };
        match vfs::resolve_e(&p.root, &full) {
            Ok(_) => 0,
            Err(e) => -e,
        }
    })
}