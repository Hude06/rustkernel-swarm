//! eventfd2(2), x86-64 syscall 290. Linux: https://man7.org/linux/man-pages/man2/eventfd.2.html
//! eventfd2 is eventfd with an explicit flags argument; same body.

use crate::syscall::Args;

pub fn call(args: &Args) -> isize {
    super::eventfd::eventfd(args.a0 as u64, args.a1 as u32)
}
