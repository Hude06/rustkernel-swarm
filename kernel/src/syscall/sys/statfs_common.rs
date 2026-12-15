//! statfs/fstatfs shared filler: the temporary filesystem every path lives on.

use crate::fs::vfs;
use crate::syscall::at;
use crate::syscall::proc;

/// struct statfs (x86-64): f_type @0, f_bsize @8, f_namelen @64, f_flags @72.
const TMPFS_MAGIC: u64 = 0x0102_1994;
const ST_RELATIME: u64 = 0x1000;

fn fill(sb: &mut [u8; 128]) {
    sb[0..8].copy_from_slice(&TMPFS_MAGIC.to_le_bytes());
    sb[8..16].copy_from_slice(&4096u64.to_le_bytes());
    sb[64..68].copy_from_slice(&255u32.to_le_bytes());
    sb[72..80].copy_from_slice(&ST_RELATIME.to_le_bytes());
}

/// statfs relative to `dirfd`; `buf_ptr` is the user statfs buffer.
pub fn statfs_at(dirfd: i64, path_ptr: usize, buf_ptr: usize) -> Result<(), isize> {
    let path = at::user_path(path_ptr)?;
    proc::with(|p| {
        let full = at::abs_path(p, dirfd, &path)?;
        vfs::resolve_e(&p.root, &full)?;
        let mut sb = [0u8; 128];
        fill(&mut sb);
        let r = crate::uaccess::copy_to_user(buf_ptr, sb.as_ptr(), sb.len());
        if r != 0 {
            return Err(-r);
        }
        Ok(())
    })
}

/// fstatfs on an open fd; `buf_ptr` is the user statfs buffer.
pub fn fstatfs_fd(fd: i64, buf_ptr: usize) -> Result<(), isize> {
    proc::with(|p| {
        let u = proc::fd_of(p, fd)?;
        let _of = p.fds.get(u).unwrap();
        let mut sb = [0u8; 128];
        fill(&mut sb);
        let r = crate::uaccess::copy_to_user(buf_ptr, sb.as_ptr(), sb.len());
        if r != 0 {
            return Err(-r);
        }
        Ok(())
    })
}