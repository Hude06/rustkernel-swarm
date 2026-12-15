//! lseek(2), x86-64 syscall 8. Linux: https://man7.org/linux/man-pages/man2/lseek.2.html
//!
//! Observed Linux 6.12 semantics (probed on the reference kernel):
//!   whence 0 (SET):  offset < 0 -> EINVAL, else pos = offset
//!   whence 1 (CUR):  pos = f_pos + offset, < 0 -> EINVAL
//!   whence 2 (END):  pos = len + offset, < 0 -> EINVAL
//!   whence 3:        offset < 0 || offset >= len -> ENXIO, else pos = offset
//!   whence 4:        offset < 0 || offset >= len -> ENXIO, else pos = len
//!   whence 5 (and beyond): EINVAL

use crate::fs::vfs::SeekFile;
use crate::syscall::{errno::*, proc, Args};

pub fn call(args: &Args) -> isize {
    let fd = args.a0 as i32 as i64;
    let off = args.a1 as isize;
    let whence = args.a2 as u32;
    proc::with(|p| -> Result<isize, isize> {
        let u = proc::fd_of(p, fd)?;
        let of = p.fds.get(u).unwrap();
        let len = of.inode.borrow().data.len() as isize;
        let pos = match whence {
            0 => {
                if off < 0 {
                    return Err(EINVAL);
                }
                off
            }
            1 => {
                let pos = of.offset as isize + off;
                if pos < 0 {
                    return Err(EINVAL);
                }
                pos
            }
            2 => {
                let pos = len + off;
                if pos < 0 {
                    return Err(EINVAL);
                }
                pos
            }
            3 | 4 => {
                if off < 0 || off as u64 >= len as u64 {
                    return Err(ENXIO);
                }
                if whence == 3 {
                    off
                } else {
                    len
                }
            }
            _ => return Err(EINVAL),
        };
        let of = p.fds.get_mut(u).unwrap();
        match of.seek(crate::fs::vfs::SeekFrom::Start(pos as usize)) {
            Ok(n) => Ok(n as isize),
            Err(e) => Err(e),
        }
    })
    .unwrap_or_else(|e: isize| -e)
}