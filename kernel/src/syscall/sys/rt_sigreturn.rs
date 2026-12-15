//! rt_sigreturn(2), x86-64 syscall 15. Linux: https://man7.org/linux/man-pages/man2/rt_sigreturn.2.html
//!
//! The handler's trampoline lands here: restore the signal frame (registers,
//! RIP/RSP/RFLAGS, the blocked mask) and re-run a restarted syscall.

use crate::signal::deliver;
use crate::syscall::Args;

pub fn call(_args: &Args) -> isize {
    deliver::sigreturn()
}
