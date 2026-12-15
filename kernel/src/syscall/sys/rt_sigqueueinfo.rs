//! rt_sigqueueinfo(2), x86-64 syscall 129. Linux: https://man7.org/linux/man-pages/man2/rt_sigqueueinfo.2.html
//!
//! Queues a signal for `pid` with an info structure. The info pointer is
//! dereferenced first, so a bad one is -EFAULT; then the pid (only the
//! calling process exists, else -ESRCH) and the signal (1..=64, else
//! -EINVAL) are checked.

use crate::signal;
use crate::proc;
use crate::syscall::{errno::*, Args};
use crate::uaccess;

pub fn call(args: &Args) -> isize {
    let pid = args.a0 as i64;
    let sig = args.a1 as u64;
    let info = args.a2 as usize;
    let mut buf = [0u8; 128];
    if uaccess::copy_from_user(buf.as_mut_ptr(), info, 128) != 0 {
        return -EFAULT;
    }
    if pid != 0 && pid as u32 != crate::task::current_pid() {
        return -ESRCH;
    }
    if sig == 0 || sig > 64 {
        return -EINVAL;
    }
    crate::proc::with(|p| p.sig.pending |= signal::bit(sig as usize));
    0
}
