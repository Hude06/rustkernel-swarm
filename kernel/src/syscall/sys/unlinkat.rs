//! unlinkat(2), x86-64 syscall 263. Linux: https://man7.org/linux/man-pages/man2/unlinkat.2.html

use crate::fs::vfs::{self, InodeKind};
use crate::syscall::{at, errno::*, proc, Args};

pub const AT_REMOVEDIR: u32 = 0x200;

pub fn call(args: &Args) -> isize {
    let flags = args.a2 as u32;
    if flags & !AT_REMOVEDIR != 0 {
        return -EINVAL;
    }
    let r = if flags & AT_REMOVEDIR != 0 {
        rmdir(args.a0 as i32 as i64, args.a1)
    } else {
        unlink(args.a0 as i32 as i64, args.a1)
    };
    match r {
        Ok(()) => 0,
        Err(e) => -e,
    }
}

/// unlink(2) semantics: remove a non-directory entry without following a
/// final symlink.
pub fn unlink(dirfd: i64, path_ptr: usize) -> Result<(), isize> {
    let path = at::user_path(path_ptr)?;
    proc::with(|p| {
        let full = at::abs_path(p, dirfd, &path)?;
        let (parent, name) = vfs::lookup_parent(&p.root, &full)?;
        if name.is_empty() || name == "." || name == ".." {
            return Err(EISDIR);
        }
        let child = parent.borrow().children.get(&name).cloned().ok_or(ENOENT)?;
        let is_dir = matches!(child.borrow().kind, InodeKind::Dir);
        if is_dir {
            return Err(EISDIR);
        }
        if full.ends_with('/') {
            return Err(ENOTDIR);
        }
        parent.borrow_mut().children.remove(&name);
        vfs::ext2_dir_rem(&parent, name.len());
        Ok(())
    })
}

/// rmdir(2) semantics: remove an empty directory.
pub fn rmdir(dirfd: i64, path_ptr: usize) -> Result<(), isize> {
    let path = at::user_path(path_ptr)?;
    proc::with(|p| {
        let full = at::abs_path(p, dirfd, &path)?;
        let (parent, name) = vfs::lookup_parent(&p.root, &full)?;
        match name.as_str() {
            "." => return Err(EINVAL),
            ".." => return Err(ENOTEMPTY),
            "" => return Err(EBUSY),
            _ => {}
        }
        let child = parent.borrow().children.get(&name).cloned().ok_or(ENOENT)?;
        {
            let c = child.borrow();
            if !matches!(c.kind, InodeKind::Dir) {
                return Err(ENOTDIR);
            }
            if !c.children.is_empty() {
                return Err(ENOTEMPTY);
            }
        }
        parent.borrow_mut().children.remove(&name);
        vfs::ext2_dir_rem(&parent, name.len());
        Ok(())
    })
}
