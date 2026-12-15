//! fallocate(2), x86-64 syscall 285. Linux: https://man7.org/linux/man-pages/man2/fallocate.2.html
//!
//! Reference behaviour (probed): a missing fd is EBADF; a negative offset or
//! length is EINVAL; mode 2 (CREATE_RANGE) is EOPNOTSUPP; mode 3 and up
//! succeed as a no-op; mode 0 extends the file with zeros and mode 1
//! (ZERO_RANGE) zeroes the range. The VFS has no unwritten extents.

use crate::syscall::{errno::*, proc, Args};

pub fn call(args: &Args) -> isize {
    let fd = args.a0 as i64;
    let mode = args.a1 as u32;
    let offset = args.a2 as i64;
    let len = args.a3 as i64;
    proc::with(|p| -> isize {
        let u = match proc::fd_of(p, fd) {
            Ok(u) => u,
            Err(e) => return -e,
        };
        if offset < 0 || len < 0 {
            return -EINVAL;
        }
        if mode == 2 {
            return -EOPNOTSUPP;
        }
        if mode >= 3 {
            return 0;
        }
        let of = p.fds.get_mut(u).unwrap();
        let data = &mut of.inode.borrow_mut().data;
        let end = offset as usize + len as usize;
        if mode == 0 {
            // KEEP_SIZE/extend: grow the file with zeros.
            if end > data.len() {
                data.resize(end, 0);
            }
        } else if mode == 1 {
            // ZERO_RANGE: zero the part of the range that exists; never grows.
            let hi = end.min(data.len());
            for b in &mut data[offset as usize..hi] {
                *b = 0;
            }
        }
        0
    })
}
