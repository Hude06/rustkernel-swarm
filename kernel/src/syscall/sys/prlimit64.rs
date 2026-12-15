//! prlimit64(2), x86-64 syscall 302. Linux: https://man7.org/linux/man-pages/man2/prlimit.2.html
//!
//! Order (kernel/sys.c): copy in the new limit (EFAULT); `resource >= RLIM_NLIMITS` -> EINVAL
//! (checked by `do_prlimit`, after the copy); the new soft limit above the hard one -> EINVAL;
//! RLIMIT_NOFILE above `nr_open` (1 MiB) -> EPERM; a pid other than 0 or the caller -> ESRCH
//! (looked up before `do_prlimit`); the old limit is copied out (EFAULT). The caller is root,
//! so raising a hard limit is allowed.

use crate::proc::{self, RLIM_NLIMITS};
use crate::syscall::errno::{EFAULT, EINVAL, EPERM, ESRCH};
use crate::syscall::Args;
use crate::uaccess;

const RLIMIT_NOFILE: usize = 7;
const NR_OPEN: u64 = 1 << 20;

/// Shared by getrlimit/setrlimit/prlimit64: apply `new` (if any) to `resource` and return the
/// old (soft, hard) pair.
pub fn do_prlimit(resource: usize, new: Option<(u64, u64)>) -> Result<(u64, u64), isize> {
    if resource >= RLIM_NLIMITS {
        return Err(EINVAL);
    }
    if let Some((cur, max)) = new {
        if cur > max {
            return Err(EINVAL);
        }
        if resource == RLIMIT_NOFILE && max > NR_OPEN {
            return Err(EPERM);
        }
    }
    Ok(proc::with(|p| {
        let old = p.rlimits[resource];
        if let Some(n) = new {
            p.rlimits[resource] = n;
        }
        old
    }))
}

pub fn call(args: &Args) -> isize {
    let (pid, resource, new_ptr, old_ptr) = (args.a0 as i32, args.a1 as u32 as usize, args.a2, args.a3);
    let mut new = [0u64; 2];
    if new_ptr != 0 && uaccess::copy_from_user_typed(&mut new, new_ptr) != 0 {
        return -EFAULT;
    }
    if resource >= RLIM_NLIMITS {
        return -EINVAL;
    }
    if pid != 0 && pid as isize != super::getpid::call(args) {
        return -ESRCH;
    }
    let old = match do_prlimit(resource, if new_ptr != 0 { Some((new[0], new[1])) } else { None }) {
        Ok(o) => o,
        Err(e) => return -e,
    };
    if old_ptr != 0 && uaccess::copy_to_user_typed(old_ptr, &[old.0, old.1]) != 0 {
        return -EFAULT;
    }
    0
}
