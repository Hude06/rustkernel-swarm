//! rt_sigprocmask(2), x86-64 syscall 14. Linux: https://man7.org/linux/man-pages/man2/sigprocmask.2.html
//!
//! Order (kernel/signal.c): `sigsetsize != 8` -> EINVAL; copy in `set` (EFAULT); a bad `how`
//! -> EINVAL (nothing changes); apply it with SIGKILL/SIGSTOP never blocked; copy the old mask
//! out (EFAULT).

use crate::proc;
use crate::signal::UNBLOCKABLE;
use crate::syscall::errno::{EFAULT, EINVAL};
use crate::syscall::Args;
use crate::uaccess;

const SIG_BLOCK: usize = 0;
const SIG_UNBLOCK: usize = 1;
const SIG_SETMASK: usize = 2;

pub fn call(args: &Args) -> isize {
    let (how, set, oset, size) = (args.a0, args.a1, args.a2, args.a3);
    if size != 8 {
        return -EINVAL;
    }
    let old = proc::with(|p| p.sig.mask);
    if set != 0 {
        let mut new: u64 = 0;
        if uaccess::copy_from_user_typed(&mut new, set) != 0 {
            return -EFAULT;
        }
        new &= !UNBLOCKABLE;
        let mask = match how as u32 as usize {
            SIG_BLOCK => old | new,
            SIG_UNBLOCK => old & !new,
            SIG_SETMASK => new,
            _ => return -EINVAL,
        };
        proc::with(|p| p.sig.mask = mask);
    }
    if oset != 0 && uaccess::copy_to_user_typed(oset, &old) != 0 {
        return -EFAULT;
    }
    0
}
