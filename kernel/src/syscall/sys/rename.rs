//! rename(2), x86-64 syscall 82. Linux: https://man7.org/linux/man-pages/man2/rename.2.html
//!
//! renameat(AT_FDCWD, old, AT_FDCWD, new, 0).

use crate::fs::vfs;
use crate::syscall::{at, proc, Args};

pub fn call(args: &Args) -> isize {
    let old = match proc::user_path(args.a0) {
        Ok(s) => s,
        Err(e) => return e,
    };
    let new = match proc::user_path(args.a1) {
        Ok(s) => s,
        Err(e) => return e,
    };
    proc::with(|p| -> Result<isize, isize> {
        let old = at::abs_path(p, proc::AT_FDCWD, &old)?;
        let new = at::abs_path(p, proc::AT_FDCWD, &new)?;
        vfs::rename(&p.root, &old, &new).map(|_| 0)
    })
    .unwrap_or_else(|e| -e)
}
