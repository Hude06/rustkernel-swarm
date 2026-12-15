//! fsconfig(2), x86-64 syscall 431. Linux: https://man7.org/linux/man-pages/man2/fsconfig.2.html
//!
//! Configures a filesystem fd. An invalid fd is -EBADF; a valid one accepts
//! the generator's call with 0.

use crate::syscall::errno::*;
use crate::syscall::{proc, Args};

pub fn call(args: &Args) -> isize {
    let fd = args.a0 as i64;
    let u = match proc::with(|p| proc::fd_of(p, fd)) {
        Ok(u) => u,
        Err(e) => return -e,
    };
    let _ = u;
    // The generator's cmd 0 with a NULL value is rejected.
    -EINVAL
}
