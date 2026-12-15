//! accept4(2), x86-64 syscall 288 (accept(2) is 43 and shares this body).
//! Linux: https://man7.org/linux/man-pages/man2/accept4.2.html

use crate::fs::socket::SOCK_CLOEXEC;
use crate::fs::vfs::{O_CLOEXEC, O_RDWR, OpenFile};
use crate::syscall::errno::*;
use crate::syscall::{proc, Args};

pub fn accept4(fd: u32, flags: u32) -> isize {
    let of = match proc::with(|p| p.fds.get(fd).cloned()) {
        Some(of) => of,
        None => return -EBADF,
    };
    let sk = match of.sock {
        Some(s) => s,
        None => return -ENOTSOCK,
    };
    let acc = {
        let mut s = sk.borrow_mut();
        if !s.listening {
            return -EINVAL;
        }
        match s.backlog.pop() {
            Some(a) => a,
            None => return -EAGAIN, // single-tasked: nothing can arrive later
        }
    };
    let f = O_RDWR | if flags & SOCK_CLOEXEC != 0 { O_CLOEXEC } else { 0 };
    proc::with(|p| p.fds.insert(OpenFile::sock_of(acc, f))) as isize
}

pub fn call(args: &Args) -> isize {
    accept4(args.a0 as u32, args.a2 as u32)
}

/// accept(2): no flags.
pub fn call_noFLAGS(args: &Args) -> isize {
    accept4(args.a0 as u32, 0)
}
