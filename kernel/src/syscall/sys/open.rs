//! open(2), x86-64 syscall 2. Linux: https://man7.org/linux/man-pages/man2/open.2.html
//! openat(AT_FDCWD, path, flags, mode).

use crate::syscall::{proc::AT_FDCWD, Args};

pub fn call(args: &Args) -> isize {
    super::openat::call(&Args { a0: AT_FDCWD as usize, a1: args.a0, a2: args.a1, a3: args.a2, ..Default::default() })
}
