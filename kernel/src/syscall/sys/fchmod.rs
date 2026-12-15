//! fchmod(2), x86-64 syscall 91. Linux: https://man7.org/linux/man-pages/man2/fchmod.2.html
//!
//! Sets the permission bits of the open file. An invalid fd yields EBADF.

use crate::syscall::{proc, Args};

pub fn call(args: &Args) -> isize {
    let fd = args.a0 as i32 as i64;
    let mode = args.a1 as u32;
    proc::with(|p| {
        let u = match proc::fd_of(p, fd) {
            Ok(u) => u,
            Err(e) => return -e,
        };
        let inode = p.fds.get(u).unwrap().inode.clone();
        let mut i = inode.borrow_mut();
        i.mode = (i.mode & 0o170000) | (mode & 0o7777);
        0
    })
}