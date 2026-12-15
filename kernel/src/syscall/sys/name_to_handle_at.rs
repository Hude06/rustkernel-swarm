//! name_to_handle_at(2), x86-64 syscall 303. Linux: https://man7.org/linux/man-pages/man2/name_to_handle_at.2.html
//!
//! Reference behaviour (probed): unknown flags are -EINVAL; a bad dfd or an
//! unreadable path is -EFAULT; a missing path is -ENOENT. The reference file
//! system hands out no file handles: a buffer below 256 bytes is -EOVERFLOW,
//! any larger buffer is -EINVAL.

use crate::syscall::{errno::*, proc, Args};
use crate::uaccess;

const HANDLE_MAX: u32 = 256;

pub fn call(args: &Args) -> isize {
    let dfd = args.a0 as i64;
    let path = args.a1 as usize;
    let fh = args.a2 as usize;
    let flags = args.a4 as u64;
    if flags != 0 {
        return -EINVAL;
    }
    if proc::with(|p| proc::fd_of(p, dfd)).is_err() {
        return -EFAULT;
    }
    let mut buf = [0u8; 256];
    let r = uaccess::copy_from_user(buf.as_mut_ptr(), path, 255);
    if r != 0 {
        return -EFAULT;
    }
    let end = buf.iter().position(|&b| b == 0).unwrap_or(255);
    let pathstr = core::str::from_utf8(&buf[..end]).unwrap_or("");
    match proc::with(|p| proc::lookup(p, dfd as i64, pathstr, false)) {
        Ok(_) => {}
        Err(e) => return -e,
    }
    let mut size = [0u8; 4];
    if uaccess::copy_from_user(size.as_mut_ptr(), fh, 4) != 0 {
        return -EFAULT;
    }
    if u32::from_ne_bytes(size) < HANDLE_MAX {
        return -EOVERFLOW;
    }
    -EINVAL
}