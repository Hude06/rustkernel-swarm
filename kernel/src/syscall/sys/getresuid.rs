//! getresuid(2), x86-64 syscall 118. Linux: https://man7.org/linux/man-pages/man2/getresuid.2.html
//!
//! Copies the real, effective and saved uids out to three user pointers (EFAULT on a bad
//! one). `/init` runs as root, so all three are 0.

use crate::proc;
use crate::syscall::errno::EFAULT;
use crate::syscall::Args;
use crate::uaccess;

pub fn call(args: &Args) -> isize {
    let (uid, euid, suid) = proc::with(|p| (p.cred.uid, p.cred.euid, p.cred.suid));
    if uaccess::copy_to_user_typed(args.a0, &uid) != 0 {
        return -EFAULT;
    }
    if uaccess::copy_to_user_typed(args.a1, &euid) != 0 {
        return -EFAULT;
    }
    if uaccess::copy_to_user_typed(args.a2, &suid) != 0 {
        return -EFAULT;
    }
    0
}
