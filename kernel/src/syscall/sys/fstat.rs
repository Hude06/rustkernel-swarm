//! fstat(2), x86-64 syscall 5. Linux: https://man7.org/linux/man-pages/man2/stat.2.html
//!
//! Linux implements fstat as newfstatat(fd, "", &sb, AT_EMPTY_PATH); do the
//! same through the shared newfstatat code (path_ptr 0 is its empty-path
//! sentinel).

use crate::syscall::Args;

use super::newfstatat;

pub fn call(args: &Args) -> isize {
    newfstatat::call(&Args {
        a0: args.a0,
        a1: 0,
        a2: args.a1,
        a3: newfstatat::AT_EMPTY_PATH as usize,
        ..Default::default()
    })
}