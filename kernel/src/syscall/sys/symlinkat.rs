//! symlinkat(2), x86-64 syscall 266. Linux: https://man7.org/linux/man-pages/man2/symlinkat.2.html

use crate::fs::vfs;
use crate::syscall::{errno::*, proc, Args};

pub fn call(args: &Args) -> isize {
    let dirfd = args.a0 as i64;
    let target = match proc::user_path(args.a1) {
        Ok(s) => s,
        Err(e) => return e,
    };
    let path = match proc::user_path(args.a2) {
        Ok(s) => s,
        Err(e) => return e,
    };
    if dirfd != proc::AT_FDCWD && proc::with(|p| p.fds.get(dirfd as u32).is_none()) {
        return -EBADF;
    }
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
        if vfs::resolve(&p.root, &full).is_some() {
            return Err(EEXIST);
        }
        vfs::symlink(&p.root, &full, &target).map(|()| 0)
    })
    .unwrap_or_else(|e: isize| -e)
}