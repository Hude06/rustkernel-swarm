//! shutdown(2), x86-64 syscall 48. Linux: https://man7.org/linux/man-pages/man2/shutdown.2.html

use crate::fs::vfs::OpenFile;
use crate::syscall::errno::*;
use crate::syscall::{proc, Args};

pub fn call(args: &Args) -> isize {
    let fd = args.a0 as u32;
    let how = args.a1 as u32;
    if how > 2 {
        return -EINVAL;
    }
    let of = match proc::with(|p| p.fds.get(fd).cloned()) {
        Some(of) => of,
        None => return -EBADF,
    };
    let sk = match of.sock {
        Some(s) => s,
        None => return -ENOTSOCK,
    };
    let mut s = sk.borrow_mut();
    if s.peer.is_none() {
        return -ENOTCONN;
    }
    s.shutdown |= match how {
        0 => 1, // SHUT_RD
        1 => 2, // SHUT_WR
        _ => 3, // SHUT_RDWR
    };
    0
}
