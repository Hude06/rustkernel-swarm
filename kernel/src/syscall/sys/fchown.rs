//! fchown(2), x86-64 syscall 93. Linux: https://man7.org/linux/man-pages/man2/fchown.2.html
//!
//! Sets the owner/group of the open file. `uid`/`gid` of -1 leave that field
//! alone. An invalid fd yields EBADF.

use crate::syscall::{proc, Args};

pub fn call(args: &Args) -> isize {
    let fd = args.a0 as i32 as i64;
    let uid = args.a1 as i64;
    let gid = args.a2 as i64;
    proc::with(|p| {
        let u = match proc::fd_of(p, fd) {
            Ok(u) => u,
            Err(e) => return -e,
        };
        let inode = p.fds.get(u).unwrap().inode.clone();
        let mut i = inode.borrow_mut();
        if uid >= 0 {
            i.uid = uid as u32;
        }
        if gid >= 0 {
            i.gid = gid as u32;
        }
        0
    })
}