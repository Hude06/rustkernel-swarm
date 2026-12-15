//! signalfd4(2), x86-64 syscall 289. Linux: https://man7.org/linux/man-pages/man2/signalfd.2.html
//! signalfd4 is signalfd with an explicit flags argument; same body.

use crate::syscall::Args;

pub fn call(args: &Args) -> isize {
    super::signalfd::signalfd(args.a0 as i64, args.a1, args.a2, args.a3 as u32)
}
