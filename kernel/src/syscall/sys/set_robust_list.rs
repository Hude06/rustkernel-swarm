//! set_robust_list(2), x86-64 syscall 273. Linux: https://man7.org/linux/man-pages/man2/set_robust_list.2.html
//!
//! `len` must be `sizeof(struct robust_list_head)` (24) else EINVAL; the head is remembered
//! unchecked (Linux only walks it at exit).

use crate::proc;
use crate::syscall::errno::EINVAL;
use crate::syscall::Args;

pub const ROBUST_LIST_HEAD_LEN: usize = 24;

pub fn call(args: &Args) -> isize {
    if args.a1 != ROBUST_LIST_HEAD_LEN {
        return -EINVAL;
    }
    proc::with(|p| p.robust_list = args.a0 as u64);
    0
}
