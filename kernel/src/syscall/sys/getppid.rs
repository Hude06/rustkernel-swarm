//! getppid(2), x86-64 syscall 110. Linux: https://man7.org/linux/man-pages/man2/getppid.2.html
//!
//! The parent's pid (0 for /init; 1 after the parent exits).

use crate::syscall::Args;

pub fn call(_args: &Args) -> isize {
    crate::task::current_ppid() as isize
}
