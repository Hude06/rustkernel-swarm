//! chmod(2), x86-64 syscall 90. Linux: https://man7.org/linux/man-pages/man2/chmod.2.html

use crate::fs::vfs::{self, S_IFLNK};
use crate::syscall::{at, errno::*, proc, Args};

pub fn call(args: &Args) -> isize {
    match chmodat(proc::AT_FDCWD, args.a0, args.a1 as u32, false) {
        Ok(()) => 0,
        Err(e) => -e,
    }
}

/// Set the permission bits (mode & 07777) of (`dirfd`, `path_ptr`), following
/// a final symlink unless `nofollow` (then Linux refuses with EOPNOTSUPP).
pub fn chmodat(dirfd: i64, path_ptr: usize, mode: u32, nofollow: bool) -> Result<(), isize> {
    let path = at::user_path(path_ptr)?;
    proc::with(|p| {
        let full = at::abs_path(p, dirfd, &path)?;
        let inode = vfs::resolve_noFollow(&p.root, &full, nofollow)?;
        let mut i = inode.borrow_mut();
        if i.mode & 0o170000 == S_IFLNK {
            return Err(EOPNOTSUPP);
        }
        i.mode = (i.mode & 0o170000) | (mode & 0o7777);
        Ok(())
    })
}
