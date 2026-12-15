//! rt_sigaction(2), x86-64 syscall 13. Linux: https://man7.org/linux/man-pages/man2/sigaction.2.html
//!
//! Order (kernel/signal.c): `sigsetsize != 8` -> EINVAL; copy in `act` (EFAULT); a signal
//! outside 1..=64, or a new action for SIGKILL/SIGSTOP -> EINVAL; store the action with
//! SIGKILL/SIGSTOP removed from its mask; copy the old action out (EFAULT).

use crate::proc;
use crate::signal::{SigAction, NSIG, SIGKILL, SIGSTOP, UNBLOCKABLE};
use crate::syscall::errno::{EFAULT, EINVAL};
use crate::syscall::Args;
use crate::uaccess;

pub fn call(args: &Args) -> isize {
    let (sig, act, oact, size) = (args.a0 as i32, args.a1, args.a2, args.a3);
    if size != 8 {
        return -EINVAL;
    }
    let mut new = SigAction::default();
    if act != 0 && uaccess::copy_from_user_typed(&mut new, act) != 0 {
        return -EFAULT;
    }
    if sig < 1 || sig as usize > NSIG || (act != 0 && (sig as usize == SIGKILL || sig as usize == SIGSTOP)) {
        return -EINVAL;
    }
    let i = sig as usize - 1;
    let old = proc::with(|p| {
        let old = p.sig.actions[i];
        if act != 0 {
            new.mask &= !UNBLOCKABLE;
            p.sig.actions[i] = new;
            crate::println!("dbg sigaction: sig={} handler={:x} flags={:x} restorer={:x}", sig, new.handler, new.flags, new.restorer);
        }
        old
    });
    if oact != 0 && uaccess::copy_to_user_typed(oact, &old) != 0 {
        return -EFAULT;
    }
    0
}
