//! readlinkat(2), x86-64 syscall 267. Linux: https://man7.org/linux/man-pages/man2/readlinkat.2.html

use crate::fs::vfs::{self, InodeKind};
use crate::syscall::{at, errno::*, proc, Args};

pub fn call(args: &Args) -> isize {
    match readlinkat(args.a0 as i32 as i64, args.a1, args.a2, args.a3 as i32) {
        Ok(n) => n as isize,
        Err(e) => -e,
    }
}

/// Copy the target of the symlink at (`dirfd`, `path_ptr`) into `buf`
/// (no NUL, truncated to `bufsiz`); returns the number of bytes copied.
pub fn readlinkat(dirfd: i64, path_ptr: usize, buf: usize, bufsiz: i32) -> Result<usize, isize> {
    if bufsiz <= 0 {
        return Err(EINVAL);
    }
    let path = at::user_path(path_ptr)?;
    let target = proc::with(|p| {
        let inode = if path.is_empty() {
            // LOOKUP_EMPTY: the dirfd itself (only a symlink if opened O_PATH).
            if dirfd == proc::AT_FDCWD {
                vfs::resolve_e(&p.root, &p.cwd)?
            } else {
                let fd = proc::fd_of(p, dirfd)?;
                p.fds.get(fd).ok_or(EBADF)?.inode.clone()
            }
        } else {
            let full = at::abs_path(p, dirfd, &path)?;
            vfs::resolve_noFollow(&p.root, &full, true)?
        };
        let i = inode.borrow();
        if let Some(g) = i.gen {
            if matches!(g, crate::fs::vfs::ProcGen::Exe(_) | crate::fs::vfs::ProcGen::Cwd(_) | crate::fs::vfs::ProcGen::Fd1(_)) {
                return Ok(crate::fs::procfs::read_link(g).into_bytes());
            }
        }
        if !matches!(i.kind, InodeKind::Link) {
            return Err(EINVAL);
        }
        Ok(i.data.clone())
    })?;
    let n = core::cmp::min(target.len(), bufsiz as usize);
    if crate::uaccess::copy_to_user(buf, target.as_ptr(), n) != 0 {
        return Err(EFAULT);
    }
    Ok(n)
}
