//! set_tid_address(2), x86-64 syscall 218. Linux: https://man7.org/linux/man-pages/man2/set_tid_address.2.html
//!
//! Remembers `tidptr` as THIS thread's `set_child_tid` (zeroed and woken when
//! this thread exits) and returns the caller's tid. The pointer is per-task:
//! a thread's exit must not clear another thread's word (glibc stores its main
//! thread's TCB tid here, so a shared per-process slot would be clobbered by
//! the first thread that exits).

use crate::syscall::Args;

pub fn call(args: &Args) -> isize {
    crate::task::current().set_tid_ptr = args.a0 as usize;
    super::gettid::call(args)
}