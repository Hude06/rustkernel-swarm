//! socket(2), x86-64 syscall 41. Linux: https://man7.org/linux/man-pages/man2/socket.2.html
//! AF_UNIX and AF_INET (protocol 0): the inet-loopback milestone runs TCP and
//! UDP over the loopback device.

use crate::fs::socket::{self, SOCK_CLOEXEC, SOCK_STREAM};
use crate::fs::vfs::{O_CLOEXEC, O_RDWR, OpenFile};
use crate::syscall::errno::*;
use crate::syscall::{proc, Args};

pub fn call(args: &Args) -> isize {
    let domain = args.a0 as u32;
    let stype = args.a1 as u32;
    let protocol = args.a2 as u32;
    if domain != socket::AF_UNIX && domain != socket::AF_INET {
        return -EAFNOSUPPORT;
    }
    if protocol != 0 {
        return -EPROTONOSUPPORT;
    }
    if stype != SOCK_STREAM && stype != 2 /* SOCK_DGRAM */ {
        return -EINVAL;
    }
    let flags = O_RDWR | if stype & SOCK_CLOEXEC != 0 { O_CLOEXEC } else { 0 };
    let of = OpenFile::sock_of(socket::shared(domain, stype & !SOCK_CLOEXEC), flags);
    proc::with(|p| p.fds.insert(of)) as isize
}
