//! fchmod(2), x86-64 syscall 91. Linux: https://man7.org/linux/man-pages/man2/chmod.2.html
//!
//! Sets the permission bits of an open file.

use crate::syscall::{errno::*, proc, Args};

pub fn call(args: &Args) -> isize {
    let fd = args.a0 as u32;
    let mode = args.a1 as u32;
    proc::with(|p| -> Result<isize, isize> {
        let of = p.fds.get(fd).ok_or(EBADF)?;
        let c = &mut *of.inode.borrow_mut();
        c.mode = (c.mode & 0o170000) | (mode & 0o7777);
        Ok(0)
    })
    .unwrap_or_else(|e: isize| -e)
}
