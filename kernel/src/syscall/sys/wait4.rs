//! wait4(2), x86-64 syscall 61. Linux: https://man7.org/linux/man-pages/man2/wait4.2.html
//!
//! Waits for a child to exit and reaps it; see `crate::task::wait4`.

use crate::syscall::Args;

pub fn call(args: &Args) -> isize {
    crate::task::wait4(args.a0 as i32 as i64, args.a1, args.a2 as u32 as usize, args.a3)
}
