//! mq_getsetattr(2), x86-64 syscall 245. Linux: https://man7.org/linux/man-pages/man3/mq_getsetattr.3.html
//!
//! Reads (and would set) the queue's attributes. The queue is unlimited in
//! message size here, so the attributes are all zero. A non-mq fd is -EBADF.

use crate::syscall::{errno::*, proc, Args};
use crate::uaccess;

pub fn call(args: &Args) -> isize {
    let fd = args.a0 as i32 as i64;
    let newattr = args.a1 as usize;
    let oldattr = args.a2 as usize;
    proc::with(|p| -> Result<isize, isize> {
        let u = match proc::fd_of(p, fd) {
            Ok(u) => u,
            Err(e) => return Err(e),
        };
        match p.fds.get(u).unwrap().mq {
            Some(_) => {}
            None => return Err(EBADF),
        }
        if newattr != 0 {
            // struct mq_attr: four u64s; nothing to change here.
            let mut buf = [0u8; 32];
            if uaccess::copy_from_user(buf.as_mut_ptr(), newattr, 32) != 0 {
                return Err(EFAULT);
            }
        }
        if oldattr != 0 {
            let attr = [0u8; 32];
            if uaccess::copy_to_user(oldattr, attr.as_ptr(), 32) != 0 {
                return Err(EFAULT);
            }
        }
        Ok(0)
    })
    .unwrap_or_else(|e: isize| -e)
}