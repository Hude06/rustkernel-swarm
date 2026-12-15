//! rt_sigaction(2), x86-64 syscall 13. Linux: https://man7.org/linux/man-pages/man2/rt_sigaction.2.html
//!
//! Order (kernel/signal.c): `sigsetsize != 8` -> EINVAL; copy in `act` (EFAULT); a signal
//! outside 1..=64, or a new action for SIGKILL/SIGSTOP -> EINVAL; store the action with
//! SIGKILL/SIGSTOP removed from its mask; copy the old action out (EFAULT).
//!
//! The user `struct sigaction` is 152 bytes: sa_handler@0, sa_mask@8 (a 128-byte sigset,
//! only its low 8 bytes carry signals 1..=64), sa_flags@136 (an int), sa_restorer@144. The
//! kernel's `SigAction` stores the same four values compactly, so the fields are mapped
//! explicitly rather than by a raw block copy.

use crate::proc;
use crate::signal::{SigAction, NSIG, SIGKILL, SIGSTOP, UNBLOCKABLE};
use crate::syscall::errno::{EFAULT, EINVAL};
use crate::syscall::Args;
use crate::uaccess;

/// Read the user `struct sigaction` at `p` into a kernel `SigAction`.
fn read_user(p: usize) -> Result<SigAction, isize> {
    let mut handler = [0u8; 8];
    if uaccess::copy_from_user(handler.as_mut_ptr(), p, 8) != 0 {
        return Err(EFAULT);
    }
    let mut mask = [0u8; 8];
    if uaccess::copy_from_user(mask.as_mut_ptr(), p + 8, 8) != 0 {
        return Err(EFAULT);
    }
    let mut flags = [0u8; 4];
    if uaccess::copy_from_user(flags.as_mut_ptr(), p + 136, 4) != 0 {
        return Err(EFAULT);
    }
    let mut restorer = [0u8; 8];
    if uaccess::copy_from_user(restorer.as_mut_ptr(), p + 144, 8) != 0 {
        return Err(EFAULT);
    }
    Ok(SigAction {
        handler: u64::from_le_bytes(handler),
        flags: u32::from_le_bytes(flags) as u64,
        restorer: u64::from_le_bytes(restorer),
        mask: u64::from_le_bytes(mask),
    })
}

/// Write a kernel `SigAction` out to the user `struct sigaction` at `p`.
fn write_user(p: usize, a: &SigAction) -> isize {
    let handler = a.handler.to_le_bytes();
    let mask = a.mask.to_le_bytes();
    let flags = (a.flags as u32).to_le_bytes();
    let restorer = a.restorer.to_le_bytes();
    if uaccess::copy_to_user(p, handler.as_ptr(), 8) != 0 {
        return -EFAULT;
    }
    if uaccess::copy_to_user(p + 8, mask.as_ptr(), 8) != 0 {
        return -EFAULT;
    }
    if uaccess::copy_to_user(p + 136, flags.as_ptr(), 4) != 0 {
        return -EFAULT;
    }
    if uaccess::copy_to_user(p + 144, restorer.as_ptr(), 8) != 0 {
        return -EFAULT;
    }
    0
}

pub fn call(args: &Args) -> isize {
    let (sig, act, oact, size) = (args.a0 as i32, args.a1, args.a2, args.a3);
    if size != 8 {
        return -EINVAL;
    }
    let mut new = SigAction::default();
    if act != 0 {
        match read_user(act) {
            Ok(a) => new = a,
            Err(e) => return -e,
        }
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
        }
        old
    });
    if oact != 0 && write_user(oact, &old) != 0 {
        return -EFAULT;
    }
    0
}
