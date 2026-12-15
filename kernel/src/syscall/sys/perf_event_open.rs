//! perf_event_open(2), x86-64 syscall 298. Linux: https://man7.org/linux/man-pages/man2/perf_event_open.2.html
//!
//! Opens a performance event. There is no PMU to count with, so the self
//! call reports -ENOENT; a pid that does not exist is -ESRCH.

use crate::syscall::{errno::*, Args};
use crate::uaccess;

pub fn call(args: &Args) -> isize {
    let attr = args.a0 as usize;
    let pid = args.a1 as i64;
    let mut size = [0u8; 4];
    if uaccess::copy_from_user(size.as_mut_ptr(), attr, 4) != 0 {
        return -EFAULT;
    }
    let size = u32::from_ne_bytes(size);
    if size < 128 {
        return -EINVAL;
    }
    if pid != 0 && pid as u32 != crate::task::current_pid() {
        return -ESRCH;
    }
    -ENOENT
}
