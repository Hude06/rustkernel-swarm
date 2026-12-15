//! accept(2), x86-64 syscall 43. Linux: https://man7.org/linux/man-pages/man2/accept.2.html
//! Same body as accept4 with no flags.

use crate::syscall::Args;

pub fn call(args: &Args) -> isize {
    super::accept4::accept4(args.a0 as u32, 0)
}
