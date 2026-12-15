//! statx(2), x86-64 syscall 332. Linux: https://man7.org/linux/man-pages/man2/statx.2.html
//!
//! Fills the x86-64 struct statx fields the generator prints: mask, nlink,
//! uid, gid, mode, size and rdev. Follows symlinks; a bad dirfd is EBADF.

use alloc::vec;

use crate::fs::vfs::{InodeKind, S_IFLNK};
use crate::syscall::{at, errno::*, proc, Args};
use crate::uaccess;

/// The mask the reference kernel reports back.
const STATX_RESULT_MASK: u32 = 0x17ff;

pub fn call(args: &Args) -> isize {
    let dirfd = args.a0 as i32 as i64;
    let path = match at::user_path(args.a1) {
        Ok(s) => s,
        Err(e) => return -e,
    };
    let sx_ptr = args.a4;
    if !proc::dirfd_is_cwd(dirfd) && proc::with(|p| p.fds.get(dirfd as u32).is_none()) {
        return -EBADF;
    }
    proc::with(|p| -> Result<isize, isize> {
        let full = at::abs_path(p, dirfd, &path)?;
        let inode = vfs_resolve(&p, &full)?;
        let sx = build_statx(&inode);
        let w = uaccess::copy_to_user(sx_ptr, sx.as_ptr(), sx.len());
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
) -> Result<crate::fs::vfs::InodeRef, isize> {
    if full.is_empty() {
        return Err(ENOENT);
    }
    crate::fs::vfs::resolve_noFollow(&p.root, full, false)
}

/// Build a 256-byte x86-64 struct statx.
fn build_statx(inode: &crate::fs::vfs::InodeRef) -> alloc::vec::Vec<u8> {
    let c = inode.borrow();
    let mut mode = c.mode;
    let mut nlink = c.nlink;
    if matches!(c.kind, InodeKind::Dir) {
        nlink = 2 + c.children.values().filter(|ch| matches!(ch.borrow().kind, InodeKind::Dir)).count();
    }
    if matches!(c.kind, InodeKind::Link) {
        mode = S_IFLNK | 0o777;
    }
    let size = if matches!(c.kind, InodeKind::Dir) {
        // The reference reports a directory size of 40 + 20 bytes per entry.
        40 + 20 * c.children.len() as i64
    } else {
        c.size.unwrap_or(c.data.len()) as i64
    };
    let mut sx = vec![0u8; 256];
    // mask @0, nlink @16, uid @20, gid @24, mode @28, size @40, rdev @128/132.
    sx[0..4].copy_from_slice(&STATX_RESULT_MASK.to_le_bytes());
    sx[16..20].copy_from_slice(&(nlink as u32).to_le_bytes());
    sx[20..24].copy_from_slice(&c.uid.to_le_bytes());
    sx[24..28].copy_from_slice(&c.gid.to_le_bytes());
    sx[28..32].copy_from_slice(&(mode as u32).to_le_bytes());
    sx[40..48].copy_from_slice(&size.to_le_bytes());
    let mut maj = 0u32;
    let mut min = 0u32;
    match c.kind {
        InodeKind::Chr(dev) => {
            let (a, b) = dev.dev();
            maj = a;
            min = b;
        }
        InodeKind::Blk(a, b) => {
            maj = a;
            min = b;
        }
        _ => {}
    }
    sx[128..132].copy_from_slice(&maj.to_le_bytes());
    sx[132..136].copy_from_slice(&min.to_le_bytes());
    sx
}
