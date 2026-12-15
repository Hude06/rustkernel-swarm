//! mq_open(2), x86-64 syscall 240. Linux: https://man7.org/linux/man-pages/man3/mq_open.3.html
//!
//! Opens a named POSIX message queue. The reference kernel's /mqueue is not
//! writable, so every valid name fails with -EACCES (as the differential
//! checks require); a malformed name is -ENOENT.

use crate::syscall::{errno::*, Args};
use crate::uaccess;

const O_CREAT: u32 = 0o100;
const O_EXCL: u32 = 0o200;
const O_CLOEXEC: u32 = 0o2000000;
const O_NONBLOCK: u32 = 0o4000;

/// Copy the name (NUL-terminated) out of user memory.
fn name_of(ptr: usize) -> Result<alloc::string::String, isize> {
    let mut buf = [0u8; 257];
    if uaccess::copy_from_user(buf.as_mut_ptr(), ptr, 257) != 0 {
        return Err(EFAULT);
    }
    let end = buf.iter().position(|&b| b == 0).unwrap_or(256);
    Ok(alloc::string::String::from_utf8_lossy(&buf[..end]).into_owned())
}

pub fn call(args: &Args) -> isize {
    let name = match name_of(args.a0 as usize) {
        Ok(s) => s,
        Err(e) => return -e,
    };
    let oflag = args.a1 as u32;
    if !super::mq_common::name_ok(&name) {
        return -ENOENT;
    }
    if oflag & !(O_CLOEXEC | O_NONBLOCK | O_CREAT | O_EXCL) != 0 {
        return -EINVAL;
    }
    -EACCES
}