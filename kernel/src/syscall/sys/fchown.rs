//! fchown(2), x86-64 syscall 93. Linux: https://man7.org/linux/man-pages/man2/chown.2.html
//!
//! Changes the owner of an open file; -1 leaves an id alone.

use crate::syscall::{errno::*, proc, Args};

pub fn call(args: &Args) -> isize {
    let fd = args.a0 as u32;
    let uid = args.a1 as i32;
    let gid = args.a2 as i32;
    proc::with(|p| -> Result<isize, isize> {
        let of = p.fds.get(fd).ok_or(EBADF)?;
        let c = &mut *of.inode.borrow_mut();
        if uid != -1 {
            c.uid = uid as u32;
        }
        if gid != -1 {
            c.gid = gid as u32;
        }
        Ok(0)
    })
    .unwrap_or_else(|e: isize| -e)
}
