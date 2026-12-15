//! mq_unlink(2), x86-64 syscall 241. Linux: https://man7.org/linux/man-pages/man2/mq_unlink.2.html
//!
//! No writable mqueuefs exists, so a well-formed name is -EACCES and a
//! malformed name is -ENOENT, as the reference kernel answers.

use crate::syscall::errno::*;
use crate::syscall::Args;
use crate::uaccess;

pub fn call(args: &Args) -> isize {
    let mut buf = [0u8; 256];
    if uaccess::copy_from_user(buf.as_mut_ptr(), args.a0, buf.len()) != 0 {
        return -EFAULT;
    }
    let end = buf.iter().position(|&b| b == 0).unwrap_or(buf.len());
    let name = &buf[..end];
    if name.first() != Some(&b'/') || name.len() < 2 {
        return -ENOENT;
    }
    -EACCES
}
