//! lchown(2), x86-64 syscall 94. Linux: https://man7.org/linux/man-pages/man2/lchown.2.html
//!
//! Like chown but acts on a final symlink instead of following it.

use crate::fs::vfs;
use crate::syscall::{at, errno::*, proc, Args};

pub fn call(args: &Args) -> isize {
    let uid = args.a1 as i32;
    let gid = args.a2 as i32;
    let path = match at::user_path(args.a0) {
        Ok(s) => s,
        Err(e) => return -e,
    };
    proc::with(|p| -> Result<isize, isize> {
        let full = at::abs_path(p, proc::AT_FDCWD, &path)?;
        let inode = vfs::resolve_noFollow(&p.root, &full, true)?;
        let c = &mut *inode.borrow_mut();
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
