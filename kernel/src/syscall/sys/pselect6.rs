//! pselect6(2), x86-64 syscall 270. Linux: https://man7.org/linux/man-pages/man2/pselect6.2.html
//!
//! select(2) plus a sigmask that is atomically installed for the wait. The
//! kernel is single-threaded and never blocks, so the sigmask and timeout are
//! not acted on; the fd-set logic is shared with select.

use crate::syscall::sys::select::do_select;
use crate::syscall::Args;

pub fn call(args: &Args) -> isize {
    do_select(args)
}
