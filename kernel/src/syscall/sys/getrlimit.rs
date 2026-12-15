//! getrlimit(2), x86-64 syscall 97. Linux: https://man7.org/linux/man-pages/man2/getrlimit.2.html
//!
//! `resource >= RLIM_NLIMITS` -> EINVAL; the (soft, hard) pair is copied out (EFAULT).

use crate::syscall::errno::EFAULT;
use crate::syscall::Args;
use crate::uaccess;

pub fn call(args: &Args) -> isize {
    match super::prlimit64::do_prlimit(args.a0 as u32 as usize, None) {
        Err(e) => -e,
        Ok(old) => {
            if uaccess::copy_to_user_typed(args.a1, &[old.0, old.1]) != 0 {
                return -EFAULT;
            }
            0
        }
    }
}
