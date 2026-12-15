//! vmsplice(2), x86-64 syscall 278. Linux: https://man7.org/linux/man-pages/man2/vmsplice.2.html
//!
//! Copies the iovec segments into a pipe. The fd must be a pipe write end;
//! a missing one is EBADF, a non-pipe EINVAL. SPLICE_F_GIFT (8) without a
//! gifted page is EINVAL, like Linux.

use crate::fs::vfs::O_NONBLOCK;
use crate::syscall::{errno::*, proc, Args};
use crate::uaccess;

const SPLICE_F_NONBLOCK: u32 = 0x2;
const SPLICE_F_GIFT: u32 = 0x8;

pub fn call(args: &Args) -> isize {
    let fd = args.a0 as i64;
    let iov_ptr = args.a1;
    let nr = args.a2 as usize;
    let flags = args.a3 as u32;
    if flags & !(SPLICE_F_NONBLOCK | SPLICE_F_GIFT | 0x4) != 0 {
        return -EINVAL;
    }
    if flags & SPLICE_F_GIFT != 0 {
        // No page was mmap'd for this call: nothing is gifted.
        return -EINVAL;
    }
    if nr == 0 || nr > 64 {
        return -EINVAL;
    }
    // Read the iovec array {void *base; size_t len;} x nr.
    let mut iov: alloc::vec::Vec<alloc::vec::Vec<u8>> = (0..nr).map(|_| alloc::vec::Vec::new()).collect();
    let mut total = 0usize;
    for i in 0..nr {
        let mut base = [0u8; 8];
        let r = uaccess::copy_from_user(base.as_mut_ptr(), iov_ptr + i * 16, 8);
        if r != 0 {
            return r;
        }
        let mut lb = [0u8; 8];
        let r = uaccess::copy_from_user(lb.as_mut_ptr(), iov_ptr + i * 16 + 8, 8);
        if r != 0 {
            return r;
        }
        let ptr = u64::from_le_bytes(base) as usize;
        let len = u64::from_le_bytes(lb) as usize;
        let mut seg = alloc::vec![0u8; len];
        if len > 0 {
            let r = uaccess::copy_from_user(seg.as_mut_ptr(), ptr, len);
            if r != 0 {
                return r;
            }
        }
        total += len;
        iov[i] = seg;
    }
    proc::with(|p| -> Result<isize, isize> {
        let u = proc::fd_of(p, fd)?;
        let pipe = p.fds.get(u).unwrap().pipe.clone().ok_or(EINVAL)?;
        let mut done = 0usize;
        for seg in iov.iter() {
            loop {
                let n = {
                    let mut pw = pipe.borrow_mut();
                    if pw.readers() == 0 {
                        return Err(EPIPE);
                    }
                    let room = 65536usize.saturating_sub(pw.buf.len());
                    let n = seg.len().min(room);
                    pw.buf.extend_from_slice(&seg[..n]);
                    n
                };
                done += n;
                if n == seg.len() {
                    break;
                }
                if n == 0 {
                    if p.fds.get(u).unwrap().flags & O_NONBLOCK != 0 {
                        return if done > 0 { Ok(done as isize) } else { Err(EAGAIN) };
                    }
                    crate::task::yield_now();
                    continue;
                }
            }
        }
        let _ = total;
        Ok(done as isize)
    })
    .unwrap_or_else(|e| -e)
}
