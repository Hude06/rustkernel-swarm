//! finit_module(2), x86-64 syscall 313. Linux: https://man7.org/linux/man-pages/man2/finit_module.2.html
//!
//! Loads a module from an open fd. There is no module loader: a bad fd is
//! -EBADF, any other fd is -ENOEXEC (the image is not a valid module).

use crate::syscall::{errno::*, proc, Args};

pub fn call(args: &Args) -> isize {
    let fd = args.a0 as i64;
    match proc::with(|p| proc::fd_of(p, fd)) {
        Err(e) => -e,
        Ok(_) => -ENOEXEC,
    }
}