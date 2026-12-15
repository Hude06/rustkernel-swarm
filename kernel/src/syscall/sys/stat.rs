//! stat(2), x86-64 syscall 4. Linux: https://man7.org/linux/man-pages/man2/stat.2.html
//!
//! stat(path, buf) == newfstatat(AT_FDCWD, path, buf, 0).

use crate::syscall::Args;

use super::newfstatat;

pub fn call(args: &Args) -> isize {
    newfstatat::call(&Args {
        a0: crate::syscall::proc::AT_FDCWD as usize,
        a1: args.a0,
        a2: args.a1,
        a3: 0,
        ..Default::default()
    })
}