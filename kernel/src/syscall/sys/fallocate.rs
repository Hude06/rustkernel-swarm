//! fallocate(2), x86-64 syscall 285. Linux: https://man7.org/linux/man-pages/man2/fallocate.2.html
//!
//! The reference extends the file only for mode 0 (keep space); mode 1
//! (zero range) touches the existing bytes without growing, mode 2
//! (unwritten) is EOPNOTSUPP, and any other mode is a no-op success. A
//! negative offset is EINVAL.

use crate::fs::vfs;
use crate::syscall::{errno::*, proc, Args};

pub fn call(args: &Args) -> isize {
    let fd = args.a0 as u32;
    let mode = args.a1 as u32;
    let off = args.a2 as i64;
    let len = args.a3;
    if off < 0 {
        return -EINVAL;
    }
    if mode == 2 {
        return -EOPNOTSUPP;
    }
    let end = (off as usize).saturating_add(len as usize);
    proc::with(|p| -> Result<isize, isize> {
        let of = p.fds.get(fd).ok_or(EBADF)?;
        let c = &mut *of.inode.borrow_mut();
        if mode == 0 && c.data.len() < end {
            // Keep-space mode grows the file with zeros.
            c.data.resize(end, 0);
            c.size = Some(c.data.len());
        }
        Ok(0)
    })
    .unwrap_or_else(|e: isize| -e)
}
