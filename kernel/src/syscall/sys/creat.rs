//! creat(2), x86-64 syscall 85. Linux: https://man7.org/linux/man-pages/man2/creat.2.html
//!
//! open(path, O_WRONLY|O_CREAT|O_TRUNC, mode).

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
        let umask = crate::proc::with(|q| q.umask) as u32;
        match vfs::open(&p.root, &mut p.fds, &full, vfs::O_WRONLY | vfs::O_CREAT | vfs::O_TRUNC, args.a1 as u32 & !umask) {
            Ok(fd) => fd as isize,
            Err(e) => -e,
        }
    })
}