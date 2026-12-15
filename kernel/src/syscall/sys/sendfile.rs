//! sendfile(2), x86-64 syscall 40. Linux: https://man7.org/linux/man-pages/man2/sendfile.2.html
//!
//! Order (fs/read_write.c): copy in `*offset` (EFAULT); `in_fd` bad or not readable -> EBADF;
//! with an offset, `in_fd` must be seekable (ESPIPE); a negative position -> EINVAL; `out_fd`
//! bad or not writable -> EBADF; an O_APPEND `out_fd` -> EINVAL; then up to `count` bytes are
//! copied. With an offset the input's file position is untouched and the new offset is copied
//! back (EFAULT); without one the input position advances.

use crate::fs::vfs::{InodeKind, ReadFile, WriteFile, O_APPEND};
use crate::syscall::errno::{EBADF, EFAULT, EINVAL, EISDIR, ESPIPE};
use crate::syscall::{proc, Args};
use crate::uaccess;

/// Linux's MAX_RW_COUNT.
const MAX_RW_COUNT: usize = 0x7fff_f000;

pub fn call(args: &Args) -> isize {
    let (out_fd, in_fd, off_ptr, count) = (args.a0 as i32 as i64, args.a1 as i32 as i64, args.a2, args.a3);
    let mut pos: i64 = 0;
    if off_ptr != 0 && uaccess::copy_from_user_typed(&mut pos, off_ptr) != 0 {
        return -EFAULT;
    }
    let r = proc::with(|p| -> Result<(isize, i64), isize> {
        let iu = proc::fd_of(p, in_fd).map_err(|_| EBADF)?;
        let inf = p.fds.get(iu).unwrap();
        if inf.flags & 3 == 1 {
            return Err(EBADF);
        }
        if off_ptr != 0 && inf.pipe.is_some() {
            return Err(ESPIPE);
        }
        if off_ptr != 0 && pos < 0 {
            return Err(EINVAL);
        }
        let ou = proc::fd_of(p, out_fd).map_err(|_| EBADF)?;
        let outf = p.fds.get(ou).unwrap();
        if outf.flags & 3 == 0 {
            return Err(EBADF);
        }
        if outf.flags & O_APPEND != 0 {
            return Err(EINVAL);
        }
        if matches!(inf.inode.borrow().kind, InodeKind::Dir) && inf.pipe.is_none() {
            return Err(EINVAL);
        }
        let count = count.min(MAX_RW_COUNT);
        if count == 0 {
            return Ok((0, pos));
        }
        // Read from the input at `pos` (or its own position), then write it all out.
        let mut buf = alloc::vec![0u8; count.min(1 << 20)];
        let inf = p.fds.get_mut(iu).unwrap();
        let saved = inf.offset;
        if off_ptr != 0 {
            inf.offset = pos as usize;
        }
        let got = match inf.read(&mut buf) {
            Ok(n) => n,
            Err(EISDIR) => return Err(EINVAL),
            Err(e) => {
                inf.offset = saved;
                return Err(e);
            }
        };
        if off_ptr != 0 {
            inf.offset = saved;
        }
        if got == 0 {
            return Ok((0, pos));
        }
        let outf = p.fds.get_mut(ou).unwrap();
        let put = outf.write(&buf[..got])?;
        if off_ptr == 0 && put < got {
            p.fds.get_mut(iu).unwrap().offset -= got - put;
        }
        Ok((put as isize, pos + put as i64))
    });
    match r {
        Err(e) => -e,
        Ok((n, newpos)) => {
            if off_ptr != 0 && uaccess::copy_to_user_typed(off_ptr, &newpos) != 0 {
                return -EFAULT;
            }
            n
        }
    }
}
