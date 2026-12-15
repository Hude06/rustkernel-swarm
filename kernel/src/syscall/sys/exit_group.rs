//! exit_group(2), x86-64 syscall 231. Linux: https://man7.org/linux/man-pages/man2/exit_group.2.html
//!
//! Ends every thread of the calling thread group with status
//! `(code & 0xff) << 8`. When /init's group exits the machine stops (Linux
//! would panic).

use crate::syscall::Args;

pub fn call(args: &Args) -> isize {
    crate::task::exit_group(((args.a0 as i32) & 0xff) << 8)
}
