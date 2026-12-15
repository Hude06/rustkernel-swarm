//! landlock_add_rule(2), x86-64 syscall 445. Linux: https://man7.org/linux/man-pages/man2/landlock_add_rule.2.html
//!
//! Adds a rule to a ruleset. A bad ruleset fd is -EBADF; the rule attribute
//! buffer is dereferenced, so NULL is -EFAULT.

use crate::syscall::{errno::*, proc, Args};
use crate::uaccess;

pub fn call(args: &Args) -> isize {
    let fd = args.a0 as i32 as i64;
    let attr = args.a2 as usize;
    let r = proc::with(|p| match proc::fd_of(p, fd) {
        Ok(_) => 0isize,
        Err(e) => -e,
    });
    if r != 0 {
        return r;
    }
    let mut v = [0u8; 8];
    if uaccess::copy_from_user(v.as_mut_ptr(), attr, 8) != 0 {
        return -EFAULT;
    }
    -EINVAL
}
