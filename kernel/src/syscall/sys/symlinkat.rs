//! symlinkat(2), x86-64 syscall 266. Linux: https://man7.org/linux/man-pages/man2/symlinkat.2.html

use crate::fs::vfs::{self, InodeKind, S_IFLNK};
use crate::syscall::{at, errno::*, proc, Args};

pub fn call(args: &Args) -> isize {
    match symlinkat(args.a0, args.a1 as i32 as i64, args.a2) {
        Ok(()) => 0,
        Err(e) => -e,
    }
}

/// Create a symlink at (`dirfd`, `link_ptr`) holding the string at `target_ptr`.
pub fn symlinkat(target_ptr: usize, dirfd: i64, link_ptr: usize) -> Result<(), isize> {
    let target = at::user_path(target_ptr)?;
    let link = at::user_path(link_ptr)?;
    if target.is_empty() {
        return Err(ENOENT);
    }
    proc::with(|p| {
        let full = at::abs_path(p, dirfd, &link)?;
        let (parent, name) = vfs::lookup_parent(&p.root, &full)?;
        if name.is_empty() || name == "." || name == ".." || parent.borrow().children.contains_key(&name) {
            return Err(EEXIST);
        }
        if full.ends_with('/') {
            return Err(ENOENT);
        }
        let l = vfs::inode(InodeKind::Link, S_IFLNK | 0o777);
        l.borrow_mut().data = target.into_bytes();
        parent.borrow_mut().children.insert(name, l);
        Ok(())
    })
}
