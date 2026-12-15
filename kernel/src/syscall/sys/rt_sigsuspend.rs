//! rt_sigsuspend(2), x86-64 syscall 130. Linux: https://man7.org/linux/man-pages/man2/rt_sigsuspend.2.html
//!
//! Atomically sets the signal mask and waits. The kernel is single-threaded:
//! a pending, unblocked signal is acted on at once. A signal whose handler
//! is the default and whose default action is to terminate ends the process,
//! as Linux does; an ignored one is discarded. With nothing pending the call
//! returns -EINTR rather than blocking forever.

use crate::signal::{self, SigAction};
use crate::proc;
use crate::syscall::{errno::*, Args};
use crate::uaccess;

pub fn call(args: &Args) -> isize {
    let mask = args.a0 as usize;
    let size = args.a1 as usize;
    if size != 8 {
        return -EINVAL;
    }
    let mut set = [0u8; 8];
    if uaccess::copy_from_user(set.as_mut_ptr(), mask, 8) != 0 {
        return -EFAULT;
    }
    let newmask = u64::from_le_bytes(set) & !signal::UNBLOCKABLE;
    crate::proc::with(|p| {
        p.sig.mask = newmask;
        let ready = p.sig.pending & !newmask;
        if ready == 0 {
            return -EINTR;
        }
        let sig = ready.trailing_zeros() + 1;
        p.sig.pending &= !signal::bit(sig as usize);
        match p.sig.actions[(sig - 1) as usize].handler {
            h if h == signal::SIG_IGN => 0,
            h if h == signal::SIG_DFL => crate::task::exit_current(sig as i32),
            _ => -EINTR,
        }
    })
}
