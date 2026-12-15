//! fchownat(2), x86-64 syscall 260. Linux: https://man7.org/linux/man-pages/man2/fchownat.2.html
//!
//! Changes an entry's owner; -1 leaves an id alone. AT_SYMLINK_NOFOLLOW
//! acts on the link itself. Bogus flags give EINVAL.

use crate::fs::vfs;
use crate::syscall::{at, errno::*, proc, Args};

const AT_SYMLINK_NOFOLLOW: u32 = 0x100;
const AT_EMPTY_PATH: u32 = 0x1000;
const AT_NO_AUTOMOUNT: u32 = 0x800;
const VALID: u32 = AT_SYMLINK_NOFOLLOW | AT_EMPTY_PATH | AT_NO_AUTOMOUNT;

pub fn call(args: &Args) -> isize {
    let dirfd = args.a0 as i32 as i64;
    let uid = args.a2 as i32;
    let gid = args.a3 as i32;
    let flags = args.a4 as u32;
    if flags & !VALID != 0 {
        return -EINVAL;
    }
    let path = match at::user_path(args.a1) {
        Ok(s) => s,
        Err(e) => return -e,
    };
    proc::with(|p| -> Result<isize, isize> {
        let full = at::abs_path(p, dirfd, &path)?;
        let nofollow = flags & AT_SYMLINK_NOFOLLOW != 0;
        let inode = if path.is_empty() && flags & AT_EMPTY_PATH != 0 {
            // Empty path with AT_EMPTY_PATH: the dirfd itself.
            if dirfd == proc::AT_FDCWD {
                return Err(ENOENT);
            }
            p.fds.get(dirfd as u32).map(|of| of.inode.clone()).ok_or(EBADF)?
        } else {
            vfs::resolve_noFollow(&p.root, &full, nofollow)?
        };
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
