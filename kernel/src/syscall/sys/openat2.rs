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
    let dirfd = args.a0 as i64;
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
        let full = if path.starts_with('/') {
            path.clone()
        } else {
            let mut s = p.cwd.clone();
            if !s.ends_with('/') {
                s.push('/');
            }
            s.push_str(&path);
            s
        };
        let opath = flags & O_PATH != 0;
        let excl = flags & (O_CREAT | O_EXCL) == O_CREAT | O_EXCL;
        let inode = if opath {
            // O_PATH never follows the final component.
            vfs::resolve_noFollow(&p.root, &full, true)?
        } else if excl {
            match vfs::resolve_noFollow(&p.root, &full, true) {
                Ok(_) => return Err(EEXIST),
                Err(ENOENT) => {
                    let umask = crate::proc::with(|q| q.umask) as u32;
                    vfs::create_follow(&p.root, &full, mode & !umask, true)?
                }
                Err(e) => return Err(e),
            }
        } else if flags & O_NOFOLLOW != 0 {
            match vfs::resolve_noFollow(&p.root, &full, true) {
                Ok(i) => {
                    if matches!(i.borrow().kind, vfs::InodeKind::Link) {
                        return Err(ELOOP);
                    }
                    i
                }
                Err(e) => return Err(e),
            }
        } else {
            match vfs::resolve_e(&p.root, &full) {
                Ok(i) => {
                    if flags & O_EXCL != 0 && flags & O_CREAT != 0 {
                        return Err(EEXIST);
                    }
                    i
                }
                Err(ENOENT) if flags & O_CREAT != 0 => {
                    let umask = crate::proc::with(|q| q.umask) as u32;
                    match vfs::create_follow(&p.root, &full, mode & !umask, flags & O_EXCL != 0) {
                        Ok(i) => i,
                        Err(e) => return Err(e),
                    }
                }
                Err(e) => return Err(e),
            }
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
