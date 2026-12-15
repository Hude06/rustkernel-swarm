//! set_tid_address(2), x86-64 syscall 218. Linux: https://man7.org/linux/man-pages/man2/set_tid_address.2.html
//!
//! Remembers `tidptr` (cleared when the thread exits) and returns the caller's tid. The
//! pointer is not checked: Linux only uses it at exit.

use crate::proc;
use crate::syscall::Args;

pub fn call(args: &Args) -> isize {
    proc::with(|p| p.clear_child_tid = args.a0 as u64);
    super::gettid::call(args)
}
