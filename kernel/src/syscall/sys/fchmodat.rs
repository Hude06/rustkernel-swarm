//! fchmodat(2), x86-64 syscall 268. Linux: https://man7.org/linux/man-pages/man2/fchmodat.2.html
//!
//! Sets an entry's permission bits. The reference kernel does not validate
//! the flags (AT_REMOVEDIR 0x200 still succeeds) and, with
//! AT_SYMLINK_NOFOLLOW on a symlink, succeeds without changing anything.

use crate::fs::vfs::{self, InodeKind, S_IFLNK};
use crate::syscall::{at, errno::*, proc, Args};

pub fn call(args: &Args) -> isize {
    let dirfd = args.a0 as i32 as i64;
    let mode = args.a2 as u32;
    let flags = args.a3 as u32;
    if !proc::dirfd_is_cwd(dirfd) && proc::with(|p| p.fds.get(dirfd as u32).is_none()) {
        return -EBADF;
    }
    let path = match at::user_path(args.a1) {
        Ok(s) => s,
        Err(e) => return -e,
    };
    let nofollow = flags & 0x100 != 0;
    proc::with(|p| -> Result<isize, isize> {
        let full = at::abs_path(p, dirfd, &path)?;
        let inode = vfs::resolve_noFollow(&p.root, &full, nofollow)?;
        let mut i = inode.borrow_mut();
        if nofollow && matches!(i.kind, InodeKind::Link) {
            // The reference succeeds and leaves the link alone.
            return Ok(0);
        }
        if i.mode & 0o170000 == S_IFLNK {
            return Err(EOPNOTSUPP);
        }
        i.mode = (i.mode & 0o170000) | (mode & 0o7777);
        Ok(0)
    })
    .unwrap_or_else(|e: isize| -e)
}
