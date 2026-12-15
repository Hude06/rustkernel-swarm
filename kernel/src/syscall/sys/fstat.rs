//! fstat(2), x86-64 syscall 5. Linux: https://man7.org/linux/man-pages/man2/fstat.2.html
//!
//! Looks the fd up and fills the same 144-byte struct stat newfstatat builds.

use crate::fs::vfs::InodeKind;
use crate::syscall::{errno::EBADF, proc, Args};
use crate::uaccess;

pub fn call(args: &Args) -> isize {
    let fd = args.a0 as i32 as i64;
    let st_ptr = args.a1;
    proc::with(|p| {
        let u = match proc::fd_of(p, fd) {
            Ok(u) => u,
            Err(e) => return -e,
        };
        let inode = p.fds.get(u).unwrap().inode.clone();
        let st = crate::syscall::sys::newfstatat::build_stat(&inode, false);
        let w = uaccess::copy_to_user(st_ptr, st.as_ptr(), st.len());
        if w != 0 {
            -w
        } else {
            0
        }
    })
}
