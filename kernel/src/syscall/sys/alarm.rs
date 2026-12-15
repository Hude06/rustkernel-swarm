//! alarm(2), x86-64 syscall 37. Linux: https://man7.org/linux/man-pages/man2/alarm.2.html
//!
//! Returns the seconds left on the previous alarm (0 when none was pending)
//! and arms `seconds`. The alarm itself never fires in this kernel, but the
//! pending value is tracked so the cancel-then-set sequence matches Linux.

use crate::syscall::Args;

static mut PENDING: u64 = 0;

pub fn call(args: &Args) -> isize {
    let secs = args.a0 as u64;
    // SAFETY: single CPU; only the syscall path touches this.
    let old = unsafe { core::mem::replace(&mut PENDING, secs) };
    old as isize
}