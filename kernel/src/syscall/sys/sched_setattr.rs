//! sched_setattr(2), x86-64 syscall 315. Linux: https://man7.org/linux/man-pages/man2/sched_setattr.2.html
//!
//! Sets the scheduling attributes of `pid` (0 = self). The attr buffer's
//! first word is its size; a size below the kernel's struct is -E2BIG and
//! an unknown pid is -ESRCH. The reference kernel keeps SCHED_OTHER for
//! everyone, so a valid call is a no-op answering 0.

use crate::syscall::{errno::*, Args};
use crate::uaccess;

const ATTR_SIZE: u32 = 48;

pub fn call(args: &Args) -> isize {
    let pid = args.a0 as i64;
    let attr = args.a1 as usize;
    if pid != 0 && pid as u32 != crate::task::current_pid() {
        return -ESRCH;
    }
    let mut hdr = [0u8; 4];
    if uaccess::copy_from_user(hdr.as_mut_ptr(), attr, 4) != 0 {
        return -EFAULT;
    }
    if u32::from_ne_bytes(hdr) < ATTR_SIZE {
        return -E2BIG;
    }
    0
}