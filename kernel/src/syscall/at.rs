//! Shared plumbing for the *at() path syscalls: turn (dirfd, path) into an
//! absolute path the VFS can walk, with Linux's EBADF/ENOTDIR rules.

use alloc::string::{String, ToString};

use crate::fs::vfs::{self, InodeKind};
use crate::syscall::{errno::*, proc::{self, Proc}};

/// The absolute path for `path` relative to `dirfd`. Absolute paths ignore
/// `dirfd` entirely (as on Linux, even a bad fd is fine). An empty path is
/// ENOENT; callers that accept AT_EMPTY_PATH handle it before calling.
pub fn abs_path(p: &Proc, dirfd: i64, path: &str) -> Result<String, isize> {
    if path.is_empty() {
        return Err(ENOENT);
    }
    if path.starts_with('/') {
        return Ok(path.to_string());
    }
    let mut base = if dirfd == proc::AT_FDCWD {
        p.cwd.clone()
    } else {
        let fd = proc::fd_of(p, dirfd)?;
        let inode = p.fds.get(fd).ok_or(EBADF)?.inode.clone();
        if !matches!(inode.borrow().kind, InodeKind::Dir) {
            return Err(ENOTDIR);
        }
        vfs::path_of(&p.root, &inode).ok_or(ENOENT)?
    };
    if !base.ends_with('/') {
        base.push('/');
    }
    base.push_str(path);
    Ok(base)
}

/// Copy a user path, mapping a bad pointer to EFAULT.
pub fn user_path(ptr: usize) -> Result<String, isize> {
    proc::user_path(ptr).map_err(|e| if e < 0 { -e } else { e })
}
