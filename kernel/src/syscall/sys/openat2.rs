//! openat2(2), x86-64 syscall 437. Linux: https://man7.org/linux/man-pages/man2/openat2.2.html
//!
//! like openat(2) plus a resolve field. The struct must be at least 24
//! bytes; resolve bits above RESOLVE_IN_ROOT give EINVAL; the reference
//! kernel answers RESOLVE_BENEATH with EXDEV.

use crate::fs::vfs::{self, O_CREAT, O_DIRECTORY, O_EXCL, O_LARGEFILE, O_NOFOLLOW, O_PATH, O_TRUNC};
use crate::syscall::{errno::*, proc, Args};

const RESOLVE_NO_SYMLINKS: u32 = 1;
const RESOLVE_NO_XDEV: u32 = 2;
const RESOLVE_NO_MAGICLINKS: u32 = 4;
const RESOLVE_BENEATH: u32 = 8;
const RESOLVE_IN_ROOT: u32 = 16;
const RESOLVE_VALID: u32 =
    RESOLVE_NO_SYMLINKS | RESOLVE_NO_XDEV | RESOLVE_NO_MAGICLINKS | RESOLVE_BENEATH | RESOLVE_IN_ROOT;

pub fn call(args: &Args) -> isize {
    let dirfd = args.a0 as i32 as i64;
    let path_ptr = args.a1;
    let how_ptr = args.a2;
    let size = args.a3;
    if size < 24 {
        return -EINVAL;
    }
    if !proc::dirfd_is_cwd(dirfd) && proc::with(|p| p.fds.get(dirfd as u32).is_none()) {
        return -EBADF;
    }
    let path = match proc::user_path(path_ptr) {
        Ok(s) => s,
        Err(e) => return e,
    };
    let mut how = [0u8; 24];
    let r = crate::uaccess::copy_from_user(how.as_mut_ptr(), how_ptr, 24);
    if r != 0 {
        return r;
    }
    // copy_struct_from_user: bytes beyond the struct must be zero.
    if size > 24 {
        let mut extra = alloc::vec![0u8; (size - 24) as usize];
        let r = crate::uaccess::copy_from_user(extra.as_mut_ptr(), how_ptr + 24, extra.len());
        if r != 0 {
            return r;
        }
        if extra.iter().any(|&b| b != 0) {
            return -E2BIG;
        }
    }
    let flags = u64::from_le_bytes(how[0..8].try_into().unwrap()) as u32;
    let mode = u64::from_le_bytes(how[8..16].try_into().unwrap()) as u32;
    let resolve = u64::from_le_bytes(how[16..24].try_into().unwrap()) as u32;
    if resolve & !RESOLVE_VALID != 0 {
        return -EINVAL;
    }
    if resolve & RESOLVE_BENEATH != 0 {
        return -EXDEV;
    }
    let _ = RESOLVE_NO_SYMLINKS | RESOLVE_NO_XDEV | RESOLVE_NO_MAGICLINKS | RESOLVE_IN_ROOT;
    proc::with(|p| -> Result<isize, isize> {
        if path.is_empty() {
            return Err(ENOENT);
        }
        let opath = flags & O_PATH != 0;
        let excl = flags & (O_CREAT | O_EXCL) == O_CREAT | O_EXCL;
        // O_PATH, O_NOFOLLOW and O_CREAT|O_EXCL never follow the final component.
        let nofollow = opath || flags & O_NOFOLLOW != 0 || excl;
        // proc::lookup resolves relative to dirfd (AT_FDCWD -> cwd, absolute ->
        // root, real dirfd -> that directory) and reports ENOTDIR for a
        // non-directory dirfd, exactly as Linux's openat2 does.
        let inode = match proc::lookup(p, dirfd, &path, nofollow) {
            Ok(i) => {
                if excl || (flags & O_EXCL != 0 && flags & O_CREAT != 0) {
                    return Err(EEXIST);
                }
                if flags & O_NOFOLLOW != 0 && matches!(i.borrow().kind, vfs::InodeKind::Link) {
                    return Err(ELOOP);
                }
                i
            }
            Err(ENOENT) if flags & O_CREAT != 0 => {
                let umask = crate::proc::with(|q| q.umask) as u32;
                create_at(p, dirfd, &path, mode & !umask, flags & O_EXCL != 0)?
            }
            Err(e) => return Err(e),
        };
        if !opath {
            if flags & O_TRUNC != 0 && matches!(inode.borrow().kind, vfs::InodeKind::File) {
                inode.borrow_mut().data.clear();
            }
            if flags & O_DIRECTORY != 0 && !matches!(inode.borrow().kind, vfs::InodeKind::Dir) {
                return Err(ENOTDIR);
            }
            if matches!(inode.borrow().kind, vfs::InodeKind::Dir) && flags & 3 != 0 {
                return Err(EISDIR);
            }
        }
        let stored = (flags & !(O_CREAT | O_EXCL | O_NOFOLLOW | O_PATH)) | O_LARGEFILE;
        let fd = p.fds.insert(vfs::OpenFile::new(inode, stored));
        Ok(fd as isize)
    })
    .unwrap_or_else(|e: isize| -e)
}

/// O_CREAT's create step for openat2, resolved relative to dirfd the same way
/// proc::lookup resolves the path.
fn create_at(p: &proc::Proc, dirfd: i64, path: &str, mode: u32, excl: bool) -> Result<vfs::InodeRef, isize> {
    if path.starts_with('/') {
        return vfs::create_follow(&p.root, path, mode, excl);
    }
    if dirfd != proc::AT_FDCWD {
        let of = p.fds.get(dirfd as u32).ok_or(EBADF)?;
        if !matches!(of.inode.borrow().kind, vfs::InodeKind::Dir) {
            return Err(ENOTDIR);
        }
        return vfs::create_follow(&of.inode, path, mode, excl);
    }
    let mut full = p.cwd.clone();
    if !full.ends_with('/') {
        full.push('/');
    }
    full.push_str(path);
    vfs::create_follow(&p.root, &full, mode, excl)
}
