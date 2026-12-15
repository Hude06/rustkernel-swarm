//! rt_sigsuspend(2), x86-64 syscall 130. Linux: https://man7.org/linux/man-pages/man2/sigsuspend.2.html
//!
//! Atomically replaces the mask with `mask` and waits for a signal; when one
//! is ready the mask is restored and the call returns -EINTR (the handler
//! runs on the way back to user mode).

use crate::proc;
use crate::signal::UNBLOCKABLE;
use crate::syscall::errno::{EFAULT, EINVAL, EINTR};
use crate::syscall::Args;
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
    let newmask = u64::from_le_bytes(set) & !UNBLOCKABLE;
    let old = proc::with(|p| {
        let o = p.sig.mask;
        p.sig.mask = newmask;
        o
    });
    loop {
        if crate::signal::deliver::sig_ready() {
            break;
        }
        crate::task::yield_now();
    }
    // Deliver the signal that woke us BEFORE restoring the blocked mask: the
    // exit path would otherwise find it re-blocked and run the handler a
    // syscall later, out of order with Linux. Stage the -EINTR we are about to
    // return so the saved frame (and thus rax after the handler) is right.
    {
        let kf = unsafe { crate::arch::syscall::user_frame() };
        kf.rax = (-EINTR) as u64;
    }
    crate::signal::deliver::deliver_now();
    proc::with(|p| p.sig.mask = old);
    -EINTR
}
