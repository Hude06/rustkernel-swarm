//! stat(2), x86-64 syscall 4. Linux: https://man7.org/linux/man-pages/man2/stat.2.html
//!
//! newfstatat(AT_FDCWD, path, st, 0): follows symlinks.

use crate::syscall::{proc, sys::newfstatat, Args};

pub fn call(args: &Args) -> isize {
    newfstatat::call(&Args {
        a0: proc::AT_FDCWD as usize,
        a1: args.a0,
        a2: args.a1,
        a3: 0,
        a4: 0,
        a5: 0,
    })
}
