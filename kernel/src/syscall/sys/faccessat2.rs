//! faccessat2(2), x86-64 syscall 439. Linux: https://man7.org/linux/man-pages/man2/access.2.html
//!
//! Order (fs/open.c `do_faccessat`): mode bits other than R/W/X -> EINVAL; flags other than
//! AT_EACCESS, AT_SYMLINK_NOFOLLOW, AT_EMPTY_PATH -> EINVAL; copy in and look up the path
//! (EFAULT, ENOENT, ENOTDIR, ELOOP, EBADF). The caller is root, so read and write are always
//! granted, and execute needs a directory or at least one execute bit (EACCES). A non-root
//! caller gets the owner/group/other bits.

use crate::fs::vfs::InodeKind;
use crate::syscall::errno::{EACCES, EINVAL};
use crate::syscall::{proc, Args};

const R_OK: u32 = 4;
const W_OK: u32 = 2;
const X_OK: u32 = 1;
const AT_EACCESS: u32 = 0x200;
const AT_SYMLINK_NOFOLLOW: u32 = 0x100;
const AT_EMPTY_PATH: u32 = 0x1000;

pub fn access_at(dirfd: i64, path_ptr: usize, mode: u32, flags: u32) -> isize {
    if mode & !(R_OK | W_OK | X_OK) != 0 {
        return -EINVAL;
    }
    if flags & !(AT_EACCESS | AT_SYMLINK_NOFOLLOW | AT_EMPTY_PATH) != 0 {
        return -EINVAL;
    }
    let path = match proc::user_path(path_ptr) {
        Ok(s) => s,
        Err(e) => return if e < 0 { e } else { -e },
    };
    let cred = crate::proc::with(|p| p.cred);
    proc::with(|p| {
        let inode = if path.is_empty() && flags & AT_EMPTY_PATH != 0 {
            if dirfd == proc::AT_FDCWD {
                match proc::lookup(p, dirfd, ".", false) {
                    Ok(i) => i,
                    Err(e) => return -e,
                }
            } else {
                match proc::fd_of(p, dirfd) {
                    Ok(u) => p.fds.get(u).unwrap().inode.clone(),
                    Err(e) => return -e,
                }
            }
        } else {
            match proc::lookup(p, dirfd, &path, flags & AT_SYMLINK_NOFOLLOW != 0) {
                Ok(i) => i,
                Err(e) => return -e,
            }
        };
        let i = inode.borrow();
        // access(2) checks with the real ids unless AT_EACCESS.
        let (uid, gid) = if flags & AT_EACCESS != 0 { (cred.fsuid, cred.fsgid) } else { (cred.uid, cred.gid) };
        let perm = i.mode & 0o777;
        if uid == 0 {
            if mode & X_OK != 0 && i.kind != InodeKind::Dir && perm & 0o111 == 0 {
                return -EACCES;
            }
            return 0;
        }
        let bits = if i.uid == uid {
            perm >> 6
        } else if i.gid == gid {
            perm >> 3
        } else {
            perm
        } & 7;
        if mode & !bits != 0 {
            return -EACCES;
        }
        0
    })
}

pub fn call(args: &Args) -> isize {
    access_at(args.a0 as i32 as i64, args.a1, args.a2 as u32, args.a3 as u32)
}
