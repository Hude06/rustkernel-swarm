//! stat(2), x86-64 syscall 4. Linux: https://man7.org/linux/man-pages/man2/stat.2.html
//!
//! stat(path, buf) == newfstatat(AT_FDCWD, path, buf, 0). Shares the
//! struct-stat builder with newfstatat.

use crate::fs::vfs;
use crate::syscall::errno::*;
use crate::syscall::{proc, Args};
use crate::uaccess;

use super::newfstatat;

pub fn call(args: &Args) -> isize {
    let path_ptr = args.a0;
    let stat_ptr = args.a1;
    let path = match proc::user_path(path_ptr) {
        Ok(s) => s,
        Err(e) => return e,
    };
    if path.is_empty() {
        return -ENOENT;
    }
    proc::with(|p| -> Result<isize, isize> {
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
        let inode = vfs::resolve_noFollow(&p.root, &full, false)?;
        let st = newfstatat::build_stat(&inode, false);
        let w = uaccess::copy_to_user(stat_ptr, st.as_ptr(), st.len());
        if w != 0 {
            return Err(-w);
        }
        Ok(0)
    })
    .unwrap_or_else(|e: isize| -e)
}
