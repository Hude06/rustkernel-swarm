//! exit_group(2), x86-64 syscall 231. Linux: https://man7.org/linux/man-pages/man2/exit_group.2.html
//!
//! Ends the calling process with status `(code & 0xff) << 8`. When /init
//! exits the machine stops (Linux would panic).

use crate::syscall::Args;

pub fn call(args: &Args) -> isize {
    crate::task::exit_current(((args.a0 as i32) & 0xff) << 8)
}
