//! listen(2), x86-64 syscall 50. Linux: https://man7.org/linux/man-pages/man2/listen.2.html

use crate::syscall::errno::*;
use crate::syscall::{proc, Args};

pub fn call(args: &Args) -> isize {
    let fd = args.a0 as u32;
    let backlog = args.a1 as i32;
    if backlog < 0 {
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
    if s.path.is_none() && s.laddr.is_none() {
        return -EINVAL; // not bound
    }
    s.listening = true;
    0
}
