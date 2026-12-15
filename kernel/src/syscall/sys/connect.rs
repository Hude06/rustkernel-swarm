//! connect(2), x86-64 syscall 42. Linux: https://man7.org/linux/man-pages/man2/connect.2.html
//! AF_UNIX only: connects to a bound (listening) unix socket in the same
//! process; the server queues the new connection for `accept`.

use super::bind::read_sockaddr;
use crate::fs::socket::{self, SOCK_STREAM};
use crate::syscall::errno::*;
use crate::syscall::{proc, Args};

pub fn call(args: &Args) -> isize {
    let fd = args.a0 as u32;
    let ua = args.a1;
    let len = args.a2;
    let of = match proc::with(|p| p.fds.get(fd).cloned()) {
        Some(of) => of,
        None => return -EBADF,
    };
    if len == 0 {
        return -EINVAL; // NULL address with zero length, as the reference
    }
    let path = match read_sockaddr(ua, len) {
        Ok(p) => p,
        Err(e) => return e,
    };
    let cli = match of.sock {
        Some(s) => s,
        None => return -ENOTSOCK,
    };
    if cli.borrow().peer.is_some() {
        return -EISCONN;
    }
    let srv = match socket::lookup(&path) {
        Some(s) if s.borrow().listening => s,
        _ => return -ECONNREFUSED,
    };
    // The accepted end: a fresh socket paired with the client.
    let acc = socket::shared(socket::AF_UNIX, SOCK_STREAM);
    cli.borrow_mut().peer = Some(acc.clone());
    acc.borrow_mut().peer = Some(cli.clone());
    srv.borrow_mut().backlog.push(acc);
    0
}
