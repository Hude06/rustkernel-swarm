//! signalfd(2), x86-64 syscall 282. Linux: https://man7.org/linux/man-pages/man2/signalfd.2.html

use crate::syscall::Args;

pub fn call(args: &Args) -> isize {
    super::signalfd4::signalfd4(args.a0 as i64, args.a1, args.a2, 0)
}
