//! setrlimit(2), x86-64 syscall 160. Linux: https://man7.org/linux/man-pages/man2/getrlimit.2.html
//!
//! Copy in the new pair (EFAULT), then the `do_prlimit` checks (bad resource, soft above hard
//! -> EINVAL; NOFILE above nr_open -> EPERM).

use crate::syscall::errno::EFAULT;
use crate::syscall::Args;
use crate::uaccess;

pub fn call(args: &Args) -> isize {
    let mut new = [0u64; 2];
    if uaccess::copy_from_user_typed(&mut new, args.a1) != 0 {
        return -EFAULT;
    }
    match super::prlimit64::do_prlimit(args.a0 as u32 as usize, Some((new[0], new[1]))) {
        Err(e) => -e,
        Ok(_) => 0,
    }
}
