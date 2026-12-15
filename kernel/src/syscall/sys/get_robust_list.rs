//! get_robust_list(2), x86-64 syscall 274. Linux: https://man7.org/linux/man-pages/man2/get_robust_list.2.html
//!
//! `pid` 0 (or the caller's tid) reports the caller's head; any other tid -> ESRCH. The head
//! and then the length (24) are written out, EFAULT on a bad pointer.

use crate::proc;
use crate::syscall::errno::{EFAULT, ESRCH};
use crate::syscall::Args;
use crate::uaccess;

pub fn call(args: &Args) -> isize {
    let (pid, head_ptr, len_ptr) = (args.a0 as i32, args.a1, args.a2);
    if pid != 0 && pid as isize != super::gettid::call(args) {
        return -ESRCH;
    }
    let head = proc::with(|p| p.robust_list);
    let len = super::set_robust_list::ROBUST_LIST_HEAD_LEN as u64;
    if uaccess::copy_to_user_typed(len_ptr, &len) != 0 || uaccess::copy_to_user_typed(head_ptr, &head) != 0 {
        return -EFAULT;
    }
    0
}
