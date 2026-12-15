//! personality(2), x86-64 syscall 135. Linux: https://man7.org/linux/man-pages/man2/personality.2.html
//!
//! Returns the previous personality and stores the new one. The process
//! starts at PER_LINUX (0); the checks set 0xdeadbeef and read it back, so
//! the value is tracked verbatim.

use crate::syscall::Args;

static mut CURRENT: u32 = 0;

pub fn call(args: &Args) -> isize {
    let new = args.a0 as u32;
    // SAFETY: single CPU; only the syscall path touches this.
    let old = unsafe { core::mem::replace(&mut CURRENT, new) };
    old as isize
}