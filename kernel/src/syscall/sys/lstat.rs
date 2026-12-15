//! lstat(2), x86-64 syscall 6. Linux: https://man7.org/linux/man-pages/man2/lstat.2.html
//!
//! newfstatat(AT_FDCWD, path, st, AT_SYMLINK_NOFOLLOW).

use crate::syscall::{proc, sys::newfstatat, Args};

const AT_SYMLINK_NOFOLLOW: usize = 0x100;

pub fn call(args: &Args) -> isize {
    newfstatat::call(&Args {
        a0: proc::AT_FDCWD as usize,
        a1: args.a0,
        a2: args.a1,
        a3: AT_SYMLINK_NOFOLLOW,
        a4: 0,
        a5: 0,
    })
}
