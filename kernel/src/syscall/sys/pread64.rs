//! pread64(2), x86-64 syscall 17. Linux: https://man7.org/linux/man-pages/man2/pread64.2.html
//!
//! read at a fixed offset; the file offset is not changed. Negative offset
//! EINVAL, pipe ESPIPE.

use crate::fs::vfs::{InodeKind, ReadFile, SeekFrom, SeekFile};
use crate::syscall::{errno::*, proc, Args};
use crate::uaccess;

pub fn call(args: &Args) -> isize {
    let (fd, ptr, count, off) = (args.a0 as i32 as i64, args.a1, args.a2, args.a3 as i64);
    if off < 0 {
        return -EINVAL;
    }
    proc::with(|p| {
        let u = match proc::fd_of(p, fd) {
            Ok(u) => u,
            Err(e) => return -e,
        };
        let of = p.fds.get(u).unwrap();
        if of.pipe.is_some() {
            return -ESPIPE;
        }
        if matches!(of.inode.borrow().kind, InodeKind::Dir) {
            return -EISDIR;
        }
        if count == 0 {
            return 0;
        }
        let saved = of.offset;
        p.fds.get_mut(u).unwrap().seek(SeekFrom::Start(off as usize)).ok();
        let of = p.fds.get_mut(u).unwrap();
        let mut buf = alloc::vec![0u8; count.min(1 << 20)];
        let k = match of.read(&mut buf) {
            Ok(0) => 0,
            Ok(k) => k,
            Err(e) => {
                of.offset = saved;
                return -e;
            }
        };
        let w = uaccess::copy_to_user(ptr, buf.as_ptr(), k);
        of.offset = saved;
        if w != 0 {
            w
        } else {
            k as isize
        }
    })
}
