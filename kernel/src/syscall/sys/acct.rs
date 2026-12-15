//! acct(2), x86-64 syscall 163. Linux: https://man7.org/linux/man-pages/man2/acct.2.html
//!
//! A NULL path disables accounting (0); a path that does not exist gives
//! ENOENT.

use crate::fs::vfs;
use crate::syscall::{errno::*, proc, Args};

pub fn call(args: &Args) -> isize {
    if args.a0 == 0 {
        return 0;
    }
    let path = match proc::user_path(args.a0) {
        Ok(p) => p,
        Err(e) => return -e,
    };
    proc::with(|p| match vfs::resolve(&p.root, &path) {
        Some(_) => 0,
        None => -ENOENT,
    })
}
