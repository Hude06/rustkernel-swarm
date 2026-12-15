//! renameat2(2), x86-64 syscall 316. Linux: https://man7.org/linux/man-pages/man2/renameat2.2.html
//!
//! renameat plus flags (REPLACE_NOREPLACE / EXCHANGE / WHITEOUT). A non-AT_FDCWD
//! dirfd must be a valid fd (EBADF otherwise); unknown flags are EINVAL.

use crate::fs::vfs;
use crate::syscall::{at, errno::EBADF, proc, Args};

pub fn call(args: &Args) -> isize {
    for dirfd in [args.a0 as i32 as i64, args.a2 as i32 as i64] {
        if dirfd != proc::AT_FDCWD {
            if proc::with(|p| p.fds.get(dirfd as u32).is_none()) {
                return -EBADF;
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
    let flags = args.a4;
    proc::with(|p| -> Result<isize, isize> {
        let old = at::abs_path(p, args.a0 as i32 as i64, &old)?;
        let new = at::abs_path(p, args.a2 as i32 as i64, &new)?;
        vfs::rename2(&p.root, &old, &new, flags as u64).map(|_| 0)
    })
    .unwrap_or_else(|e| -e)
}
