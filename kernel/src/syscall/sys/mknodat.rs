//! mknodat(2), x86-64 syscall 259. Linux: https://man7.org/linux/man-pages/man2/mknodat.2.html
//!
//! Creates a FIFO, character, block, socket or regular node. An existing
//! entry (or a directory) is EEXIST; a directory mode is EPERM; a mode
//! without type bits creates a regular file, as the reference does.
//! mknod(2) (syscall 133) shares `mknod_at` with AT_FDCWD.

use crate::fs::vfs::{self, CharDev, InodeKind, S_IFBLK, S_IFCHR, S_IFDIR, S_IFIFO, S_IFREG, S_IFSOCK};
use crate::syscall::{at, errno::*, proc, Args};

/// The shared body of mknodat(2) and mknod(2).
pub fn mknod_at(dirfd: i64, path_ptr: usize, mode: u32, dev: u64) -> Result<(), isize> {
    let path = at::user_path(path_ptr)?;
    let maj = ((dev >> 8) & 0xfff) as u32;
    let min = (dev & 0xff) as u32;
    proc::with(|p| -> Result<(), isize> {
        let full = at::abs_path(p, dirfd, &path)?;
        let (parent, name) = vfs::lookup_parent(&p.root, &full)?;
        if name.is_empty() || name == "." || name == ".." || parent.borrow().children.contains_key(&name) {
            return Err(EEXIST);
        }
        let typebits = mode & 0o170000;
        let kind = match typebits {
            S_IFIFO => InodeKind::Fifo,
            S_IFCHR => InodeKind::Chr(CharDev::Raw(maj, min)),
            S_IFBLK => InodeKind::Blk(maj, min),
            S_IFSOCK => InodeKind::Sock,
            S_IFDIR => return Err(EPERM),
            // No type bits: a regular file, as the reference does.
            _ => InodeKind::File,
        };
        // Linux's mknod applies the umask to the permission bits; a mode
        // without type bits still makes a regular file.
        let umask = crate::proc::with(|q| q.umask) as u32;
        let perms = mode & 0o7777 & !umask;
        let m = if typebits == 0 { S_IFREG | perms } else { typebits | perms };
        let i = vfs::inode(kind, m);
        parent.borrow_mut().children.insert(name, i);
        Ok(())
    })
}

pub fn call(args: &Args) -> isize {
    let dirfd = args.a0 as i32 as i64;
    let mode = args.a2 as u32;
    let dev = args.a3 as u64;
    match mknod_at(dirfd, args.a1, mode, dev) {
        Ok(()) => 0,
        Err(e) => -e,
    }
}
