//! timerfd_create(2), x86-64 syscall 283. Linux: https://man7.org/linux/man-pages/man2/timerfd_create.2.html
//!
//! A valid clock id (0..=9, 11) and O_CLOEXEC/O_NONBLOCK flags; anything else
//! is EINVAL. The fd is pipe-backed (create/close only in the checks).

use crate::syscall::errno::EINVAL;
use crate::syscall::sys::ev_common::{make, FD_VALID};
use crate::syscall::Args;

pub fn call(args: &Args) -> isize {
    let clk = args.a0 as i64;
    if !(matches!(clk, 0..=9) || clk == 11) {
        return -EINVAL;
    }
    let flags = args.a1 as u32;
    if flags & !FD_VALID != 0 {
        return -EINVAL;
    }
    make(flags)
}