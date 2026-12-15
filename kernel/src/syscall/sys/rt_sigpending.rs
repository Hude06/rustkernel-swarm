//! rt_sigpending(2), x86-64 syscall 127. Linux: https://man7.org/linux/man-pages/man2/sigpending.2.html
//!
//! `sigsetsize > 8` -> EINVAL; otherwise the blocked-and-pending signals are copied out
//! (only `sigsetsize` bytes of them, as Linux does), EFAULT on a bad pointer.

use crate::proc;
use crate::syscall::errno::{EFAULT, EINVAL};
use crate::syscall::Args;
use crate::uaccess;

pub fn call(args: &Args) -> isize {
    let (set, size) = (args.a0, args.a1);
    if size > 8 {
        return -EINVAL;
    }
    let pending: u64 = proc::with(|p| p.sig.pending & p.sig.mask);
    let bytes = pending.to_le_bytes();
    if uaccess::copy_to_user(set, bytes.as_ptr(), size) != 0 {
        return -EFAULT;
    }
    0
}
