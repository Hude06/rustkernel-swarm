//! rt_sigqueueinfo(2), x86-64 syscall 129. Linux: https://man7.org/linux/man-pages/man2/rt_sigqueueinfo.2.html
//!
//! Sends `sig` to `pid` with the siginfo at `info` (its si_code is used).

use crate::signal::deliver::{self, SI_USER};
use crate::syscall::errno::{ESRCH, EINVAL, EFAULT};
use crate::syscall::Args;
use crate::uaccess;

pub fn call(args: &Args) -> isize {
    let (pid, sig, info) = (args.a0 as i64, args.a1 as u64, args.a2);
    if info == 0 {
        return -EFAULT;
    }
    if sig == 0 || sig > 64 {
        return -EINVAL;
    }
    let mut si = [0u8; 128];
    if uaccess::copy_from_user(si.as_mut_ptr(), info, 128) != 0 {
        return -EFAULT;
    }
    let code = i32::from_le_bytes(si[8..12].try_into().unwrap());
    let code = if code == 0 { SI_USER } else { code };
    let targets = crate::task::signal_group(pid);
    if targets.is_empty() {
        return -ESRCH;
    }
    for t in targets {
        deliver::send(t, sig as usize, code, None).ok();
    }
    0
}
