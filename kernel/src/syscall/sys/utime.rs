//! utime(2), x86-64 syscall 132. Linux: https://man7.org/linux/man-pages/man2/utime.2.html
//!
//! Sets an entry's access/modify times. The reference reads the two timespec
//! seconds as atime and mtime (ignoring the nanoseconds) and follows symlinks.

use crate::fs::vfs;
use crate::syscall::{at, errno::*, proc, Args};
use crate::uaccess;

pub fn call(args: &Args) -> isize {
    let path = match at::user_path(args.a0) {
        Ok(s) => s,
        Err(e) => return -e,
    };
    let tv_ptr = args.a1;
    proc::with(|p| -> Result<isize, isize> {
        let full = at::abs_path(p, proc::AT_FDCWD, &path)?;
        let inode = vfs::resolve_noFollow(&p.root, &full, false)?;
        // times == NULL: leave the times alone but still succeed.
        if tv_ptr == 0 {
            return Ok(0);
        }
        let mut tv = [0i64; 2];
        let w = uaccess::copy_from_user(tv.as_mut_ptr() as *mut u8, tv_ptr, 16);
        if w != 0 {
            return Err(-w);
        }
        let c = &mut *inode.borrow_mut();
        c.atime = (tv[0], 0);
        c.mtime = (tv[1], 0);
        Ok(0)
    })
    .unwrap_or_else(|e: isize| -e)
}
