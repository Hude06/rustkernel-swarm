//! rt_sigtimedwait(2), x86-64 syscall 128. Linux: https://man7.org/linux/man-pages/man2/rt_sigtimedwait.2.html
//!
//! Waits for one of the signals in `uset`. The sigset size must be 8, else
//! -EINVAL. The kernel is single-threaded and never blocks, so a signal that
//! is already pending (and unblocked) is returned at once; otherwise -EAGAIN.

use crate::signal;
use crate::proc;
use crate::syscall::{errno::*, Args};
use crate::uaccess;

pub fn call(args: &Args) -> isize {
    let uset = args.a0 as usize;
    let size = args.a3 as usize;
    if size != 8 {
        return -EINVAL;
    }
    if uset == 0 {
        return -EFAULT;
    }
    let mut set = [0u8; 8];
    if uaccess::copy_from_user(set.as_mut_ptr(), uset, 8) != 0 {
        return -EFAULT;
    }
    let uset = u64::from_le_bytes(set);
    crate::proc::with(|p| {
        let ready = p.sig.pending & !p.sig.mask & !signal::UNBLOCKABLE & uset;
        if ready == 0 {
            return -EAGAIN;
        }
        let sig = ready.trailing_zeros() + 1;
        p.sig.pending &= !signal::bit(sig as usize);
        sig as isize
    })
}
