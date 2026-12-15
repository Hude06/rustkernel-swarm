//! mkdir(2), x86-64 syscall 83. Linux: https://man7.org/linux/man-pages/man2/mkdir.2.html
//! mkdirat(AT_FDCWD, path, mode).

use crate::syscall::{proc::AT_FDCWD, Args};

pub fn call(args: &Args) -> isize {
    super::mkdirat::call(&Args { a0: AT_FDCWD as usize, a1: args.a0, a2: args.a1, ..Default::default() })
}
