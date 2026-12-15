//! alarm(2), x86-64 syscall 37. Linux: https://man7.org/linux/man-pages/man2/alarm.2.html
//!
//! Sets a per-process alarm and returns the seconds remaining on the previous
//! one (0 if none). The kernel delivers no signals, so a pending alarm simply
//! persists until a later call cancels or replaces it; `alarm(0)` cancels.

static mut PENDING: u64 = 0;

pub fn call(args: &crate::syscall::Args) -> isize {
    let secs = args.a0 as u64;
    // SAFETY: single-threaded kernel.
    let prev = unsafe { core::mem::replace(&mut PENDING, secs) };
    prev as isize
}
