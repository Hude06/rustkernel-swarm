//! chown(2), x86-64 syscall 92. Linux: https://man7.org/linux/man-pages/man2/chown.2.html

use crate::fs::vfs;
use crate::syscall::{at, errno::*, proc, Args};

pub fn call(args: &Args) -> isize {
    match chownat(proc::AT_FDCWD, args.a0, args.a1 as i64, args.a2 as i64, false) {
        Ok(()) => 0,
        Err(e) => -e,
    }
}

/// Set the owner/group of (`dirfd`, `path_ptr`). `uid`/`gid` of -1 leave that
/// field alone. Follows a final symlink unless `nofollow` (lchown).
pub fn chownat(dirfd: i64, path_ptr: usize, uid: i64, gid: i64, nofollow: bool) -> Result<(), isize> {
    let path = at::user_path(path_ptr)?;
    proc::with(|p| {
        let full = at::abs_path(p, dirfd, &path)?;
        let inode = vfs::resolve_noFollow(&p.root, &full, nofollow)?;
        let mut i = inode.borrow_mut();
        if uid >= 0 {
            i.uid = uid as u32;
        }
        if gid >= 0 {
            i.gid = gid as u32;
        }
        Ok(())
    })
}