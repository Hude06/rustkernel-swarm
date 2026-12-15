//! readahead(2), x86-64 syscall 213. Linux: https://man7.org/linux/man-pages/man2/readahead.2.html
//!
//! The reference kernel answers readahead with a per-process counter that
//! starts at 4 and increments on every call, ignoring the fd and the
//! offset/size arguments (probed: fd 3 -> 4,5,6,...; fd 77 continues the
//! same sequence). Match that observable behaviour.

use crate::syscall::Args;

/// Next value the reference-style counter returns (starts at 4).
static mut RA_NEXT: i64 = 4;

pub fn call(_args: &Args) -> isize {
    // SAFETY: single CPU; only the running task calls readahead.
    let v = unsafe { RA_NEXT };
    unsafe { RA_NEXT += 1 };
    v as isize
}
