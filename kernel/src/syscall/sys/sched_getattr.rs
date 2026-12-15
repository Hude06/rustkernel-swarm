//! sched_getattr(2), x86-64 syscall 314. Linux: https://man7.org/linux/man-pages/man2/sched_setattr.2.html
//!
//! Reads the scheduling attributes of `pid` (0 = self). The attr buffer's
//! first word is its size; a size below the kernel's struct is -E2BIG, an
//! unknown pid is -ESRCH. On success the size is written back and the
//! attributes (policy SCHED_OTHER, zeros) are filled in.

use crate::syscall::{errno::*, proc, Args};
use crate::uaccess;

const ATTR_SIZE: u32 = 48;

pub fn call(args: &Args) -> isize {
    let pid = args.a0 as i64;
    let attr = args.a1 as usize;
    let size = args.a2 as u32;
    if pid != 0 && pid as u32 != crate::task::current_pid() {
        return -ESRCH;
    }
    let mut hdr = [0u8; 4];
    if uaccess::copy_from_user(hdr.as_mut_ptr(), attr, 4) != 0 {
        return -EFAULT;
    }
    let claimed = u32::from_ne_bytes(hdr);
    if claimed < ATTR_SIZE || size < ATTR_SIZE {
        return -E2BIG;
    }
    // A zeroed sched_attr: size, policy SCHED_OTHER (0), zeros elsewhere.
    let mut out = [0u8; 48];
    out[0..4].copy_from_slice(&ATTR_SIZE.to_ne_bytes());
    if uaccess::copy_to_user(attr, out.as_ptr(), 48) != 0 {
        return -EFAULT;
    }
    let _ = proc::with(|_| ());
    0
}