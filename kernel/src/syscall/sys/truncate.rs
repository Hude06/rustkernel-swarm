//! truncate(2), x86-64 syscall 76. Linux: https://man7.org/linux/man-pages/man2/truncate.2.html
//!
//! Sets the file size. A size beyond the contents is kept as an override
//! (sparse), so huge values succeed like Linux instead of exhausting memory.

use crate::fs::vfs;
use crate::syscall::errno::{ENOENT, EISDIR};
use crate::syscall::{proc, Args};

fn trunc(p: &proc::Proc, path: &str, len: usize) -> Result<(), isize> {
    let inode = vfs::resolve(&p.root, path).ok_or(ENOENT)?;
    let mut c = inode.borrow_mut();
    if matches!(c.kind, vfs::InodeKind::Dir) {
        return Err(EISDIR);
    }
    if len < c.data.len() {
        c.data.resize(len, 0);
    }
    c.size = Some(len);
    Ok(())
}

pub fn call(args: &Args) -> isize {
    let path = match proc::user_path(args.a0) {
        Ok(s) => s,
        Err(e) => return e,
    };
    let len = args.a1;
    proc::with(|p| trunc(p, &path, len).map(|_| 0).unwrap_or_else(|e| -e))
}
