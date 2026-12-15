//! getpeername(2), x86-64 syscall 52. Linux: https://man7.org/linux/man-pages/man2/getpeername.2.html
//! AF_UNIX: writes the peer's bound address, or family 0 when the peer has
//! none (a socketpair end has no name).

use super::getsockname::write_name;
use crate::fs::socket;
use crate::syscall::errno::*;
use crate::syscall::{proc, Args};

pub fn call(args: &Args) -> isize {
    let fd = args.a0 as u32;
    let of = match proc::with(|p| p.fds.get(fd).cloned()) {
        Some(of) => of,
        None => return -EBADF,
    };
    let sk = match of.sock {
        Some(s) => s,
        None => return -ENOTSOCK,
    };
    if sk.borrow().domain == socket::AF_INET {
        let laddr = sk.borrow().peer.as_ref().and_then(|p| p.borrow().laddr);
        return super::getsockname::write_name_inet(args.a1, args.a2, &laddr);
    }
    let path = match sk.borrow().peer.as_ref() {
        Some(p) => p.borrow().path.clone(),
        None => return -ENOTCONN,
    };
    write_name(args.a1, args.a2, &path)
}
