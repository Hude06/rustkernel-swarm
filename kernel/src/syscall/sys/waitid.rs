//! waitid(2), x86-64 syscall 247. Linux: https://man7.org/linux/man-pages/man2/waitid.2.html
//!
//! Waits for a child to change state and reaps it, filling a siginfo; see
//! `crate::task::waitid`.

use crate::syscall::Args;

pub fn call(args: &Args) -> isize {
    crate::task::waitid(args.a0 as i32, args.a1 as i32, args.a2, args.a3, args.a4)
}
