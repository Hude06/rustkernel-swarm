//! exit(2), x86-64 syscall 60. Linux: https://man7.org/linux/man-pages/man2/exit.2.html
//!
//! Tasks are single-threaded processes, so ending the thread ends the process.

use crate::syscall::Args;

pub fn call(args: &Args) -> isize {
    crate::task::exit_current(((args.a0 as i32) & 0xff) << 8)
}
