//! readlinkat(2), x86-64 syscall 267. Linux: https://man7.org/linux/man-pages/man2/readlink.2.html
//!
//! Order (fs/stat.c): `bufsiz <= 0` -> EINVAL; copy in the path (EFAULT); look it up without
//! following the last link (ENOENT, ENOTDIR, ELOOP, EBADF); not a symlink -> EINVAL (ENOENT for
//! an empty path); copy out at most `bufsiz` bytes of the target, no NUL (EFAULT).

use crate::fs::vfs::InodeKind;
use crate::syscall::errno::{EFAULT, EINVAL};
use crate::syscall::{proc, Args};
use crate::uaccess;

pub fn readlink_at(dirfd: i64, path_ptr: usize, buf: usize, bufsiz: i32) -> isize {
    if bufsiz <= 0 {
        return -EINVAL;
    }
    let path = match proc::user_path(path_ptr) {
        Ok(s) => s,
        Err(e) => return if e < 0 { e } else { -e },
    };
    proc::with(|p| {
        let inode = match proc::lookup(p, dirfd, &path, true) {
            Ok(i) => i,
            Err(e) => return -e,
        };
        let i = inode.borrow();
        if i.kind != InodeKind::Link {
            return -EINVAL;
        }
        let n = i.data.len().min(bufsiz as usize);
        if uaccess::copy_to_user(buf, i.data.as_ptr(), n) != 0 {
            return -EFAULT;
        }
        n as isize
    })
}

pub fn call(args: &Args) -> isize {
    readlink_at(args.a0 as i32 as i64, args.a1, args.a2, args.a3 as i32)
}
