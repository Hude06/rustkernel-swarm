//! copy_file_range(2), x86-64 syscall 326. Linux: https://man7.org/linux/man-pages/man2/copy_file_range.2.html
//!
//! Copies up to `len` bytes from one file to another, advancing both file
//! offsets. A NULL offset pointer means "use the current file offset"; a
//! negative offset is -EINVAL. The same fd on both ends is -EINVAL.

use crate::fs::vfs::{InodeKind, ReadFile, WriteFile};
use crate::syscall::{errno::*, proc, Args};
use crate::uaccess;

/// Read the offset pointer: NULL -> None (use file offset), else the i64.
fn off_of(ptr: usize) -> Result<Option<i64>, isize> {
    if ptr == 0 {
        return Ok(None);
    }
    let mut v = [0u8; 8];
    if uaccess::copy_from_user(v.as_mut_ptr(), ptr, 8) != 0 {
        return Err(EFAULT);
    }
    Ok(Some(i64::from_ne_bytes(v)))
}

pub fn call(args: &Args) -> isize {
    let infd = args.a0 as i32 as i64;
    let ino = args.a1;
    let outfd = args.a2 as i32 as i64;
    let ooo = args.a3;
    let len = args.a4;
    if len < 0 {
        return -EINVAL;
    }
    if len == 0 {
        return 0;
    }
    let ino = match off_of(ino) {
        Ok(v) => v,
        Err(e) => return -e,
    };
    let ooo = match off_of(ooo) {
        Ok(v) => v,
        Err(e) => return -e,
    };
    proc::with(|p| -> Result<isize, isize> {
        let iu = match proc::fd_of(p, infd) {
            Ok(u) => u,
            Err(e) => return Err(e),
        };
        let ou = match proc::fd_of(p, outfd) {
            Ok(u) => u,
            Err(e) => return Err(e),
        };
        if !p.fds.get(iu).unwrap().readable() {
            return Err(EBADF);
        }
        if !p.fds.get(ou).unwrap().writable() {
            return Err(EBADF);
        }
        if iu == ou {
            return Err(EINVAL);
        }
        if let Some(o) = ino {
            if o < 0 {
                return Err(EINVAL);
            }
        }
        if let Some(o) = ooo {
            if o < 0 {
                return Err(EINVAL);
            }
        }
        let inode = p.fds.get(iu).unwrap().inode.clone();
        if matches!(inode.borrow().kind, InodeKind::Dir) {
            return Err(EISDIR);
        }
        let mut buf = alloc::vec![0u8; len.min(1 << 20) as usize];
        let n = {
            let inf = p.fds.get_mut(iu).unwrap();
            if let Some(o) = ino {
                inf.offset = o as usize;
            }
            match inf.read(&mut buf) {
                Ok(0) => 0,
                Ok(k) => k,
                Err(e) => return Err(e),
            }
        };
        if n == 0 {
            return Ok(0);
        }
        let outf = p.fds.get_mut(ou).unwrap();
        if let Some(o) = ooo {
            outf.offset = o as usize;
        }
        match outf.write(&buf[..n]) {
            Ok(k) => Ok(k as isize),
            Err(e) => Err(e),
        }
    })
    .unwrap_or_else(|e: isize| -e)
}