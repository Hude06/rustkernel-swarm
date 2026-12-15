//! openat(2), x86-64 syscall 257. Linux: https://man7.org/linux/man-pages/man2/openat.2.html

use crate::fs::vfs::{self, O_CREAT, O_DIRECTORY, O_EXCL, O_NOFOLLOW, O_TRUNC};
use crate::syscall::{errno::*, proc, Args};

/// Flags Linux's openat rejects with EINVAL.
const VALID_FLAGS: u32 = O_CREAT | O_EXCL | O_TRUNC | 0o1 | 0o2 | 0o4000 | 0o2000 | 0o2000000 | 0o200000 | O_NOFOLLOW;

pub fn call(args: &Args) -> isize {
    // dirfd is an int: the upper 32 bits of rdi are undefined at the syscall
    // instruction, so truncate to i32 before comparing with AT_FDCWD (as
    // Linux does).
    let dirfd = args.a0 as i32 as i64;
    let path_ptr = args.a1;
    let flags = args.a2 as u32;
    let mode = args.a3 as u32;
    if flags & !VALID_FLAGS != 0 {
        return -EINVAL;
    }
    if dirfd != proc::AT_FDCWD && proc::with(|p| p.fds.get(dirfd as u32).is_none()) {
        return -EBADF;
    }
    let path = match proc::user_path(path_ptr) {
        Ok(s) => s,
        Err(e) => return e,
    };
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
        let excl = flags & (O_CREAT | O_EXCL) == O_CREAT | O_EXCL;
        // O_CREAT|O_EXCL never follows the final component: any entry there,
        // even a dangling or looping symlink, is EEXIST.
        let inode = if excl {
            match vfs::resolve_noFollow(&p.root, &full, true) {
                Ok(_) => return Err(EEXIST),
                Err(ENOENT) => {
                    let umask = crate::proc::with(|q| q.umask) as u32;
                    vfs::create_follow(&p.root, &full, mode & !umask, true)?
                }
                Err(e) => return Err(e),
            }
        // O_NOFOLLOW applies to the final component only.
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
        if flags & O_TRUNC != 0 && matches!(inode.borrow().kind, vfs::InodeKind::File) {
            inode.borrow_mut().data.clear();
        }
        if flags & O_DIRECTORY != 0 && !matches!(inode.borrow().kind, vfs::InodeKind::Dir) {
            return Err(ENOTDIR);
        }
        if matches!(inode.borrow().kind, vfs::InodeKind::Dir) && flags & 3 != 0 {
            return Err(EISDIR);
        }
        // 64-bit Linux forces O_LARGEFILE on every open(2)-family call; fcntl(F_GETFL) shows it.
        let fd = p.fds.insert(vfs::OpenFile::new(inode, (flags & !(O_CREAT | O_EXCL | O_NOFOLLOW)) | vfs::O_LARGEFILE));
        Ok(fd as isize)
    })
    .unwrap_or_else(|e: isize| -e)
}