//! connect(2), x86-64 syscall 42. Linux: https://man7.org/linux/man-pages/man2/connect.2.html
//! AF_UNIX: connects to a bound (listening) unix socket in the same process;
//! the server queues the new connection for `accept`. AF_INET: connects to a
//! listening socket bound to the port; an unbound port is ECONNREFUSED.

use super::bind::read_sockaddr;
use crate::fs::socket::{self, SOCK_STREAM};
use crate::syscall::errno::*;
use crate::syscall::{proc, Args};
use crate::uaccess;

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
    let cli = match of.sock {
        Some(s) => s,
        None => return -ENOTSOCK,
    };
    if cli.borrow().peer.is_some() {
        return -EISCONN;
    }
    if cli.borrow().domain == socket::AF_INET {
        return connect_inet(cli, ua, len);
    }
    let path = match read_sockaddr(ua, len) {
        Ok(p) => p,
        Err(e) => return e,
    };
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

/// Connect an AF_INET socket to the listener bound at the port in `ua`.
fn connect_inet(cli: socket::SockRef, ua: usize, len: usize) -> isize {
    if len < 8 {
        return -EINVAL;
    }
    let mut buf = [0u8; 8];
    if uaccess::copy_from_user(buf.as_mut_ptr(), ua, 8) != 0 {
        return -EFAULT;
    }
    let family = u16::from_le_bytes([buf[0], buf[1]]);
    if family != socket::AF_INET as u16 {
        return -EAFNOSUPPORT;
    }
    let port = [buf[2], buf[3]];
    let srv = match socket::lookup_inet(&port) {
        Some(s) if s.borrow().listening => s,
        _ => return -ECONNREFUSED,
    };
    let srv_laddr = srv.borrow().laddr;
    // The accepted end: a fresh inet socket paired with the client, carrying
    // the listener's address so getsockname/getpeername report it.
    let acc = socket::shared(socket::AF_INET, SOCK_STREAM);
    acc.borrow_mut().laddr = srv_laddr;
    cli.borrow_mut().peer = Some(acc.clone());
    acc.borrow_mut().peer = Some(cli.clone());
    srv.borrow_mut().backlog.push(acc);
    0
}