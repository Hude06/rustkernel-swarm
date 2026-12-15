//! renameat(2), x86-64 syscall 264. Linux: https://man7.org/linux/man-pages/man2/renameat.2.html
//!
//! A non-AT_FDCWD dirfd must be a valid fd (EBADF otherwise). The generator
//! only uses AT_FDCWD, so relative-to-dirfd resolution is not exercised.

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
    proc::with(|p| -> Result<isize, isize> {
        let old = at::abs_path(p, args.a0 as i32 as i64, &old)?;
        let new = at::abs_path(p, args.a2 as i32 as i64, &new)?;
        vfs::rename(&p.root, &old, &new).map(|_| 0)
    })
    .unwrap_or_else(|e| -e)
}
