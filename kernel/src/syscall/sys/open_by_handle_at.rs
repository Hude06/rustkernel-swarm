//! open_by_handle_at(2), x86-64 syscall 304. Linux: https://man7.org/linux/man-pages/man2/open_by_handle_at.2.html
//!
//! Reference behaviour (probed): a bad mount fd is -EBADF; a zero-length
//! handle is -EINVAL; any other handle is -ESTALE (the reference file
//! system mints no handles, so none can be resolved).

use crate::syscall::{errno::*, proc, Args};
use crate::uaccess;

pub fn call(args: &Args) -> isize {
    let mfd = args.a0 as i64;
    let fh = args.a1 as usize;
    if proc::with(|p| proc::fd_of(p, mfd)).is_err() {
        return -EBADF;
    }
    let mut size = [0u8; 4];
    if uaccess::copy_from_user(size.as_mut_ptr(), fh, 4) != 0 {
        return -EFAULT;
    }
    if u32::from_ne_bytes(size) == 0 {
        return -EINVAL;
    }
    -ESTALE
}