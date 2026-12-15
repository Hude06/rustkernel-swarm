//! newfstatat(2), x86-64 syscall 262. Linux: https://man7.org/linux/man-pages/man2/stat.2.html
//!
//! Fills the x86-64 `struct stat` fields the generator prints: nlink, mode,
//! uid, gid and size.

use alloc::string::String;
use alloc::vec;

use crate::fs::vfs::{InodeKind, S_IFLNK};
use crate::syscall::{errno::*, proc, Args};
use crate::uaccess;

pub const AT_SYMLINK_NOFOLLOW: u32 = 0x100;
pub const AT_EMPTY_PATH: u32 = 0x1000;
const AT_REMOVEDIR: u32 = 0x200;
const VALID: u32 = AT_SYMLINK_NOFOLLOW | AT_EMPTY_PATH | AT_REMOVEDIR | 0x800; // AT_NO_AUTOMOUNT

pub fn call(args: &Args) -> isize {
    // dirfd is an int: the upper 32 bits of rdi are undefined at the syscall
    // instruction, so truncate to i32 before comparing with AT_FDCWD (as
    // Linux does).
    let dirfd = args.a0 as i32 as i64;
    let path_ptr = args.a1;
    let stat_ptr = args.a2;
    let flags = args.a3 as u32;
    if flags & !VALID != 0 {
        return -EINVAL;
    }
    if dirfd != proc::AT_FDCWD && proc::with(|p| p.fds.get(dirfd as u32).is_none()) {
        return -EBADF;
    }
    // path_ptr == 0 is an internal sentinel (fstat passes it) meaning "empty
    // path, do not read from user memory".
    let path = if path_ptr == 0 {
        String::new()
    } else {
        match proc::user_path(path_ptr) {
            Ok(s) => s,
            Err(e) => return e,
        }
    };
    proc::with(|p| -> Result<isize, isize> {
        // Empty path: with AT_EMPTY_PATH, stat the dirfd itself (or the cwd
        // for AT_FDCWD) -- this is how fstat(2) is implemented on Linux.
        let inode = if path.is_empty() {
            if flags & AT_EMPTY_PATH == 0 {
                return Err(ENOENT);
            }
            if dirfd == proc::AT_FDCWD {
                vfs_resolve(p, &p.cwd, false)?
            } else {
                let fd = proc::fd_of(p, dirfd)?;
                p.fds.get(fd).ok_or(EBADF)?.inode.clone()
            }
        } else {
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
            let nofollow = flags & AT_SYMLINK_NOFOLLOW != 0 || flags & AT_REMOVEDIR != 0;
            match vfs_resolve(&p, &full, nofollow) {
                Ok(i) => i,
                Err(e) => return Err(e),
            }
        };
        let nofollow = flags & AT_SYMLINK_NOFOLLOW != 0 || flags & AT_REMOVEDIR != 0;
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
fn build_stat(inode: &crate::fs::vfs::InodeRef, nofollow: bool) -> alloc::vec::Vec<u8> {
    let c = inode.borrow();
    let mut mode = c.mode;
    let mut size = c.data.len() as i64;
    let mut nlink = 1u64;
    if matches!(c.kind, InodeKind::Dir) {
        nlink = 2 + c.children.values().filter(|ch| matches!(ch.borrow().kind, InodeKind::Dir)).count() as u64;
    }
    if nofollow && matches!(c.kind, InodeKind::Link) {
        mode = S_IFLNK | 0o777;
        size = c.data.len() as i64;
    }
    let mut st = vec![0u8; 144];
    // st_nlink @16, st_mode @24, st_uid @28, st_gid @32, st_rdev @40, st_size @48.
    st[16..24].copy_from_slice(&nlink.to_le_bytes());
    st[24..28].copy_from_slice(&(mode as u32).to_le_bytes());
    st[28..32].copy_from_slice(&c.uid.to_le_bytes());
    st[32..36].copy_from_slice(&c.gid.to_le_bytes());
    if let InodeKind::Chr(dev) = c.kind {
        // Linux's new_encode_dev: (minor & 0xff) | ((maj & 0xfff) << 8) |
        // ((maj & !0xfff) << 12).
        let (maj, min) = match dev {
            crate::fs::vfs::CharDev::Null => (1u32, 3u32),
            crate::fs::vfs::CharDev::Zero => (1, 5),
            crate::fs::vfs::CharDev::Console => (5, 1),
            crate::fs::vfs::CharDev::Raw(a, b) => (a, b),
        };
        let rdev = (min & 0xff) | ((maj & 0xfff) << 8) | ((maj & !0xfff) << 12);
        st[40..48].copy_from_slice(&(rdev as u64).to_le_bytes());
    }
    st[48..56].copy_from_slice(&size.to_le_bytes());
    // st_atim @72, st_mtim @88 (each {sec i64, nsec u64}).
    st[72..80].copy_from_slice(&c.atime.0.to_le_bytes());
    st[80..88].copy_from_slice(&(c.atime.1 as u64).to_le_bytes());
    st[88..96].copy_from_slice(&c.mtime.0.to_le_bytes());
    st[96..104].copy_from_slice(&(c.mtime.1 as u64).to_le_bytes());
    st
}