//! futimesat(2), x86-64 syscall 261. Linux: https://man7.org/linux/man-pages/man2/utimes.2.html
//!
//! utimes relative to a directory file descriptor.

use crate::fs::vfs;
use crate::syscall::{at, errno::*, proc, Args};
use crate::uaccess;

pub fn call(args: &Args) -> isize {
    let dirfd = args.a0 as i32 as i64;
    let path = match at::user_path(args.a1) {
        Ok(s) => s,
        Err(e) => return -e,
    };
    let tv_ptr = args.a2;
    if !proc::dirfd_is_cwd(dirfd) && proc::with(|p| p.fds.get(dirfd as u32).is_none()) {
        return -EBADF;
    }
    proc::with(|p| -> Result<isize, isize> {
        let full = at::abs_path(p, dirfd, &path)?;
        let inode = vfs::resolve_noFollow(&p.root, &full, false)?;
        if tv_ptr == 0 {
            return Ok(0);
        }
        let mut tv = [0i64; 4];
        let w = uaccess::copy_from_user(tv.as_mut_ptr() as *mut u8, tv_ptr, 32);
        if w != 0 {
            return Err(-w);
        }
        let c = &mut *inode.borrow_mut();
        c.atime = (tv[0], (tv[1] as i64) * 1000);
        c.mtime = (tv[2], (tv[3] as i64) * 1000);
        Ok(0)
    })
    .unwrap_or_else(|e: isize| -e)
}
