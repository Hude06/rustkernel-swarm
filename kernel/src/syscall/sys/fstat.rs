//! fstat(2), x86-64 syscall 5. Linux: https://man7.org/linux/man-pages/man2/fstat.2.html
//!
//! Stats the file behind an open fd. Shares the struct-stat builder with
//! newfstatat so the field layout stays identical.

use crate::syscall::errno::*;
use crate::syscall::{proc, Args};
use crate::uaccess;

use super::newfstatat;

pub fn call(args: &Args) -> isize {
    let fd = args.a0 as i64;
    let stat_ptr = args.a1;
    proc::with(|p| -> Result<isize, isize> {
        let u = proc::fd_of(p, fd)?;
        let inode = p.fds.get(u).ok_or(EBADF)?.inode.clone();
        let st = newfstatat::build_stat(&inode, false);
        let w = uaccess::copy_to_user(stat_ptr, st.as_ptr(), st.len());
        if w != 0 {
            return Err(-w);
        }
        Ok(0)
    })
    .unwrap_or_else(|e: isize| -e)
}
