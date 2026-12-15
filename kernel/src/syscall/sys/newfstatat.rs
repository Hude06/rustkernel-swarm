//! newfstatat(2), x86-64 syscall 262. Linux: https://man7.org/linux/man-pages/man2/stat.2.html
//!
//! Fills the x86-64 `struct stat` fields the generator prints: nlink, mode,
//! uid, gid and size.

use alloc::vec;

use crate::fs::vfs::{InodeKind, S_IFLNK};
use crate::syscall::{errno::*, proc, Args};
use crate::uaccess;

const AT_SYMLINK_NOFOLLOW: u32 = 0x100;
const AT_EMPTY_PATH: u32 = 0x1000;
const AT_REMOVEDIR: u32 = 0x200;
const VALID: u32 = AT_SYMLINK_NOFOLLOW | AT_EMPTY_PATH | AT_REMOVEDIR | 0x800; // AT_NO_AUTOMOUNT

pub fn call(args: &Args) -> isize {
    let dirfd = args.a0 as i64;
    let path_ptr = args.a1;
    let stat_ptr = args.a2;
    let flags = args.a3 as u32;
    if flags & !VALID != 0 {
        return -EINVAL;
    }
    if !proc::dirfd_is_cwd(dirfd) && proc::with(|p| p.fds.get(dirfd as u32).is_none()) {
        return -EBADF;
    }
    let path = match proc::user_path(path_ptr) {
        Ok(s) => s,
        Err(e) => return e,
    };
    proc::with(|p| -> Result<isize, isize> {
        let full = if path.is_empty() {
            if flags & AT_EMPTY_PATH != 0 && dirfd == proc::AT_FDCWD {
                p.cwd.clone()
            } else {
                return Err(ENOENT);
            }
        } else if path.starts_with('/') {
            path.clone()
        } else {
            let mut s = p.cwd.clone();
            if !s.ends_with('/') {
                s.push('/');
            }
            s.push_str(&path);
            s
        };
        let nofollow = flags & AT_SYMLINK_NOFOLLOW != 0 || flags & AT_REMOVEDIR != 0;
        let inode = match vfs_resolve(&p, &full, nofollow) {
            Ok(i) => i,
            Err(e) => return Err(e),
        };
        let st = build_stat(&inode, nofollow);
        let w = uaccess::copy_to_user(stat_ptr, st.as_ptr(), st.len());
        if w != 0 {
            return Err(-w);
        }
        Ok(0)
    })
    .unwrap_or_else(|e: isize| -e)
}

fn vfs_resolve(
    p: &proc::Proc,
    full: &str,
    nofollow: bool,
) -> Result<crate::fs::vfs::InodeRef, isize> {
    if full.is_empty() {
        return Err(ENOENT);
    }
    crate::fs::vfs::resolve_noFollow(&p.root, full, nofollow)
}

/// Build a 144-byte x86-64 struct stat.
pub fn build_stat(inode: &crate::fs::vfs::InodeRef, nofollow: bool) -> alloc::vec::Vec<u8> {
    let c = inode.borrow();
    let mut mode = c.mode;
    let mut size = c.size.unwrap_or(c.data.len());
    let mut nlink = c.nlink;
    if matches!(c.kind, InodeKind::Dir) {
        nlink = 2 + c.children.values().filter(|ch| matches!(ch.borrow().kind, InodeKind::Dir)).count();
    }
    if nofollow && matches!(c.kind, InodeKind::Link) {
        mode = S_IFLNK | 0o777;
        size = c.data.len();
    }
    let mut st = vec![0u8; 144];
    // st_nlink @16, st_mode @24, st_uid @28, st_gid @32, st_rdev @40, st_size @48.
    st[16..24].copy_from_slice(&nlink.to_le_bytes());
    st[24..28].copy_from_slice(&(mode as u32).to_le_bytes());
    st[28..32].copy_from_slice(&c.uid.to_le_bytes());
    st[32..36].copy_from_slice(&c.gid.to_le_bytes());
    if let InodeKind::Chr(dev) = c.kind {
        let (maj, min) = dev.dev();
        let rdev = ((maj as u64) << 8) | (min as u64);
        st[40..48].copy_from_slice(&rdev.to_le_bytes());
    }
    if let InodeKind::Blk(maj, min) = c.kind {
        let rdev = ((maj as u64) << 8) | (min as u64);
        st[40..48].copy_from_slice(&rdev.to_le_bytes());
    }
    let size = c.size.unwrap_or(size as usize) as i64;
    st[48..56].copy_from_slice(&size.to_le_bytes());
    // st_atim @72, st_mtim @88 (each {sec i64, nsec u64}).
    st[72..80].copy_from_slice(&c.atime.0.to_le_bytes());
    st[80..88].copy_from_slice(&(c.atime.1 as u64).to_le_bytes());
    st[88..96].copy_from_slice(&c.mtime.0.to_le_bytes());
    st[96..104].copy_from_slice(&(c.mtime.1 as u64).to_le_bytes());
    st
}