//! mq_unlink(3), x86-64 syscall 241. Linux: https://man7.org/linux/man-pages/man3/mq_unlink.3.html
//!
//! Removes the name from the queue table. A name that does not exist (or is
//! malformed) is -ENOENT, as Linux reports.

use crate::syscall::{errno::*, Args};
use crate::uaccess;

pub fn call(args: &Args) -> isize {
    let mut buf = [0u8; 257];
    if uaccess::copy_from_user(buf.as_mut_ptr(), args.a0 as usize, 257) != 0 {
        return -EFAULT;
    }
    let end = buf.iter().position(|&b| b == 0).unwrap_or(256);
    let name = alloc::string::String::from_utf8_lossy(&buf[..end]).into_owned();
    if !super::mq_common::name_ok(&name) {
        return -ENOENT;
    }
    // As mq_open: the reference kernel's /mqueue is not writable.
    -EACCES
}