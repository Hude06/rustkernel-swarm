//! mknodat(2), x86-64 syscall 259. Linux: https://man7.org/linux/man-pages/man2/mknodat.2.html
//!
//! Creates a FIFO, device node, socket or regular file at (`dirfd`, `path`).
//! An existing name is EEXIST; a missing parent is ENOENT; a directory mode
//! is EPERM; a mode with no file-type bits makes a regular file (mode 0
//! included, as Linux does). `dev` is decoded the Linux way: major =
//! (dev >> 8) & 0xfff, minor = (dev & 0xff) | ((dev >> 12) & !0xff).

use crate::fs::vfs::{self, CharDev, InodeKind};
use crate::syscall::at;
use crate::syscall::errno::*;
use crate::syscall::{proc, Args};

/// Decode a Linux device number into (major, minor).
pub fn decode_dev(dev: u64) -> (u32, u32) {
    let maj = ((dev >> 8) & 0xfff) as u32;
    let min = ((dev & 0xff) | ((dev >> 12) & !0xff)) as u32;
    (maj, min)
}

pub fn mknod_at(dirfd: i64, path_ptr: usize, mode: u32, dev: u64) -> Result<(), isize> {
    let path = at::user_path(path_ptr)?;
    proc::with(|p| {
        let full = at::abs_path(p, dirfd, &path)?;
        let (parent, name) = vfs::lookup_parent(&p.root, &full)?;
        if parent.borrow().children.contains_key(&name) {
            return Err(EEXIST);
        }
        let (maj, min) = decode_dev(dev);
        let umask = crate::proc::with(|q| q.umask) as u32;
        let mode = mode & !umask;
        let kind = match mode & 0o170000 {
            vfs::S_IFIFO => InodeKind::Fifo,
            vfs::S_IFCHR => InodeKind::Chr(CharDev::Raw(maj, min)),
            vfs::S_IFBLK => InodeKind::Blk(maj, min),
            vfs::S_IFSOCK => InodeKind::Sock,
            vfs::S_IFREG => InodeKind::File,
            vfs::S_IFDIR => return Err(EPERM),
            // No file-type bits: Linux makes a regular file (mode 0 included).
            _ => InodeKind::File,
        };
        // Ensure the file-type bits are present so stat reports the type even
        // for a mode-0 node (Linux stores S_IFREG there).
        let mode = if mode & 0o170000 == 0 { vfs::S_IFREG | mode } else { mode };
        let i = vfs::inode(kind, mode);
        parent.borrow_mut().children.insert(name, i);
        Ok(())
    })
}

pub fn call(args: &Args) -> isize {
    let dirfd = args.a0 as i32 as i64;
    match mknod_at(dirfd, args.a1, args.a2 as u32, args.a3 as u64) {
        Ok(()) => 0,
        Err(e) => -e,
    }
}