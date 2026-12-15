//! getresgid(2), x86-64 syscall 120. Linux: https://man7.org/linux/man-pages/man2/getresgid.2.html
//!
//! Copies the real, effective and saved gids out to three user pointers (EFAULT on a bad
//! one). `/init` runs as root, so all three are 0.

use crate::proc;
use crate::syscall::errno::EFAULT;
use crate::syscall::Args;
use crate::uaccess;

pub fn call(args: &Args) -> isize {
    let (gid, egid, sgid) = proc::with(|p| (p.cred.gid, p.cred.egid, p.cred.sgid));
    if uaccess::copy_to_user_typed(args.a0, &gid) != 0 {
        return -EFAULT;
    }
    if uaccess::copy_to_user_typed(args.a1, &egid) != 0 {
        return -EFAULT;
    }
    if uaccess::copy_to_user_typed(args.a2, &sgid) != 0 {
        return -EFAULT;
    }
    0
}
