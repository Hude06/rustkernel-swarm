//! rt_tgsigqueueinfo(2), x86-64 syscall 297. Linux: https://man7.org/linux/man-pages/man2/rt_tgsigqueueinfo.2.html
//!
//! Queues a signal for a specific thread. The info pointer is dereferenced
//! first (-EFAULT); then the tid (only the calling thread exists, else
//! -ESRCH) and the signal (1..=64, else -EINVAL).

use crate::signal;
use crate::proc;
use crate::syscall::{errno::*, Args};
use crate::uaccess;

pub fn call(args: &Args) -> isize {
    let tgid = args.a0 as i64;
    let tid = args.a1 as i64;
    let sig = args.a2 as u64;
    let info = args.a3 as usize;
    let mut buf = [0u8; 128];
    if uaccess::copy_from_user(buf.as_mut_ptr(), info, 128) != 0 {
        return -EFAULT;
    }
    if tid != 0 && tid as u32 != crate::task::current_pid() {
        return -ESRCH;
    }
    let _ = tgid;
    if sig == 0 || sig > 64 {
        return -EINVAL;
    }
    crate::proc::with(|p| p.sig.pending |= signal::bit(sig as usize));
    0
}
