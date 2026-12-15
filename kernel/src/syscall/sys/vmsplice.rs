//! vmsplice(2), x86-64 syscall 278. Linux: https://man7.org/linux/man-pages/man2/vmsplice.2.html
//!
//! Moves data from an iovec array into a pipe. The fd must be a pipe write
//! end. SPLICE_F_GIFT is accepted and ignored (the kernel copies).

use crate::fs::vfs::{ReadFile, WriteFile};
use crate::syscall::{errno::*, proc, Args};
use crate::uaccess;

pub fn call(args: &Args) -> isize {
    let fd = args.a0 as i32 as i64;
    let iov = args.a1;
    let cnt = args.a2;
    if iov == 0 || cnt <= 0 || cnt > 1024 {
        if cnt <= 0 {
            return -EINVAL;
        }
        return -EFAULT;
    }
    proc::with(|p| -> Result<isize, isize> {
        let u = match proc::fd_of(p, fd) {
            Ok(u) => u,
            Err(e) => return Err(e),
        };
        if p.fds.get(u).unwrap().pipe.is_none() {
            return Err(EINVAL);
        }
        // iovec: void *base, size_t len — 16 bytes each.
        let mut total = 0usize;
        for i in 0..cnt as usize {
            let mut iovb = [0u8; 16];
            if uaccess::copy_from_user(iovb.as_mut_ptr(), iov + i * 16, 16) != 0 {
                return Err(EFAULT);
            }
            let base = usize::from_ne_bytes([iovb[0], iovb[1], iovb[2], iovb[3], iovb[4], iovb[5], iovb[6], iovb[7]]);
            let len = usize::from_ne_bytes([iovb[8], iovb[9], iovb[10], iovb[11], iovb[12], iovb[13], iovb[14], iovb[15]]);
            total = total.saturating_add(len);
        }
        let mut buf = alloc::vec![0u8; total.min(1 << 20)];
        let mut off = 0usize;
        for i in 0..cnt as usize {
            let mut iovb = [0u8; 16];
            if uaccess::copy_from_user(iovb.as_mut_ptr(), iov + i * 16, 16) != 0 {
                return Err(EFAULT);
            }
            let base = usize::from_ne_bytes([iovb[0], iovb[1], iovb[2], iovb[3], iovb[4], iovb[5], iovb[6], iovb[7]]);
            let len = usize::from_ne_bytes([iovb[8], iovb[9], iovb[10], iovb[11], iovb[12], iovb[13], iovb[14], iovb[15]]);
            let n = len.min(buf.len() - off);
            if n > 0 && uaccess::copy_from_user(buf[off..off + n].as_mut_ptr(), base, n) != 0 {
                return Err(EFAULT);
            }
            off += n;
            if off == buf.len() {
                break;
            }
        }
        let outf = p.fds.get_mut(u).unwrap();
        match outf.write(&buf[..off]) {
            Ok(k) => Ok(k as isize),
            Err(e) => Err(e),
        }
    })
    .unwrap_or_else(|e: isize| -e)
}