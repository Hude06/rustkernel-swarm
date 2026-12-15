//! statfs(2), x86-64 syscall 137. Linux: https://man7.org/linux/man-pages/man2/statfs.2.html
//!
//! The reference kernel reports one fixed filesystem for every path:
//! f_type 0x1021994, f_bsize 4096, f_namelen 255, f_flags 0x1000. A missing
//! path is ENOENT, a bad pointer EFAULT.

use crate::fs::vfs;
use crate::syscall::{at, errno::*, proc, Args};
use crate::uaccess;

/// x86-64 struct statfs field offsets the generator prints.
const F_TYPE: usize = 0;
const F_BSIZE: usize = 8;
const F_NAMELEN: usize = 64;
const F_FLAGS: usize = 72;

pub fn fill_statfs(sb: &mut [u8; 128]) {
    sb[F_TYPE..F_TYPE + 8].copy_from_slice(&0x1021994u64.to_le_bytes());
    sb[F_BSIZE..F_BSIZE + 8].copy_from_slice(&4096u64.to_le_bytes());
    sb[F_NAMELEN..F_NAMELEN + 4].copy_from_slice(&255u32.to_le_bytes());
    sb[F_FLAGS..F_FLAGS + 8].copy_from_slice(&0x1000u64.to_le_bytes());
}

pub fn call(args: &Args) -> isize {
    let path = match at::user_path(args.a0) {
        Ok(s) => s,
        Err(e) => return -e,
    };
    let sb_ptr = args.a1;
    proc::with(|p| -> Result<isize, isize> {
        let full = at::abs_path(p, proc::AT_FDCWD, &path)?;
        // The path must exist; the filesystem answer is constant.
        vfs::resolve_noFollow(&p.root, &full, false)?;
        let mut sb = [0u8; 128];
        fill_statfs(&mut sb);
        let w = uaccess::copy_to_user(sb_ptr, sb.as_ptr(), 128);
        if w != 0 {
            return Err(-w);
        }
        Ok(0)
    })
    .unwrap_or_else(|e: isize| -e)
}
