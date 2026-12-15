//! rt_tgsigqueueinfo(2), x86-64 syscall 297. Linux: https://man7.org/linux/man-pages/man2/rt_sigqueueinfo.2.html
//!
//! Like rt_sigqueueinfo but for a thread: tgid and tid must name the same
//! task (this kernel has no threads yet).

use crate::signal::deliver::{self, SI_USER};
use crate::syscall::errno::{ESRCH, EINVAL, EFAULT};
use crate::syscall::Args;
use crate::uaccess;

pub fn call(args: &Args) -> isize {
    let (tgid, tid, sig, info) = (args.a0 as i64, args.a1 as i64, args.a2 as u64, args.a3);
    if info == 0 {
        return -EFAULT;
    }
    if sig == 0 || sig > 64 {
        return -EINVAL;
    }
    if tgid != tid {
        return -ESRCH;
    }
    let mut si = [0u8; 128];
    if uaccess::copy_from_user(si.as_mut_ptr(), info, 128) != 0 {
        return -EFAULT;
    }
    let code = i32::from_le_bytes(si[8..12].try_into().unwrap());
    let code = if code == 0 { SI_USER } else { code };
    match deliver::send(tid as u32, sig as usize, code, None) {
        Ok(()) => 0,
        Err(e) => -e,
    }
}
