//! linkat(2), x86-64 syscall 265. Linux: https://man7.org/linux/man-pages/man2/linkat.2.html
//!
//! AT_SYMLINK_FOLLOW follows a final symlink in oldpath; without it the link
//! is made to the symlink inode itself.

use crate::fs::vfs;
use crate::syscall::{at, errno::EINVAL, proc, Args};

const AT_SYMLINK_FOLLOW: usize = 0x400;

pub fn call(args: &Args) -> isize {
    let flags = args.a4;
    if flags & !AT_SYMLINK_FOLLOW != 0 {
        return -EINVAL;
    }
    // A non-AT_FDCWD dirfd must be a valid fd (the generator only uses
    // AT_FDCWD, but Linux answers EBADF for a bad one).
    for dirfd in [args.a0 as i32 as i64, args.a2 as i32 as i64] {
        if dirfd != proc::AT_FDCWD {
            if proc::with(|p| p.fds.get(dirfd as u32).is_none()) {
                return -crate::syscall::errno::EBADF;
            }
        }
    }
    let old = match proc::user_path(args.a1) {
        Ok(s) => s,
        Err(e) => return e,
    };
    let new = match proc::user_path(args.a3) {
        Ok(s) => s,
        Err(e) => return e,
    };
    proc::with(|p| -> Result<isize, isize> {
        let old = at::abs_path(p, args.a0 as i32 as i64, &old)?;
        let new = at::abs_path(p, args.a2 as i32 as i64, &new)?;
        vfs::link_at(&p.root, &old, &new, flags & AT_SYMLINK_FOLLOW != 0).map(|_| 0)
    })
    .unwrap_or_else(|e| -e)
}
