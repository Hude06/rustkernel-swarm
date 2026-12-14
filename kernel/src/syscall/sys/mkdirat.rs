//! mkdirat(2), x86-64 syscall 258. Linux: https://man7.org/linux/man-pages/man2/mkdir.2.html

use alloc::string::ToString;
use alloc::vec;

use crate::fs::vfs::{self, S_IFDIR};
use crate::syscall::{errno::*, proc, Args};

pub fn call(args: &Args) -> isize {
    let dirfd = args.a0 as i64;
    let path_ptr = args.a1;
    let mode = args.a2 as u32;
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
        if vfs::resolve(&p.root, &full).is_some() {
            return Err(EEXIST);
        }
        // Parent must exist and be a directory.
        let parent = match vfs::parent_of(&p.root, &full) {
            Some(pp) => pp,
            None => return Err(ENOENT),
        };
        if !matches!(parent.borrow().kind, vfs::InodeKind::Dir) {
            return Err(ENOTDIR);
        }
        let d = vfs::inode(vfs::InodeKind::Dir, S_IFDIR | (mode & 0o7777));
        let name = full.rsplit('/').next().unwrap_or("").to_string();
        parent.borrow_mut().children.insert(name, d);
        Ok(0)
    })
    .unwrap_or_else(|e: isize| -e)
}