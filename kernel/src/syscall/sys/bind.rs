//! bind(2), x86-64 syscall 49. Linux: https://man7.org/linux/man-pages/man2/bind.2.html
//! AF_UNIX: pathname or abstract (leading NUL) addresses. AF_INET: a port on
//! 127.0.0.0/8; a port already bound is EADDRINUSE unless SO_REUSEADDR.

use alloc::vec::Vec;
use crate::fs::socket;
use crate::fs::vfs::OpenFile;
use crate::syscall::errno::*;
use crate::syscall::{proc, Args};
use crate::uaccess;

/// Read a `sockaddr_un` from user memory. Returns the address bytes.
pub fn read_sockaddr(ua: usize, len: usize) -> Result<Vec<u8>, isize> {
    if len < 2 || len > 110 {
        return Err(EINVAL);
    }
    // family(2) + up to 108 path bytes; copy the whole sockaddr_un area.
    let mut buf = [0u8; 2 + 108];
    let n = core::cmp::min(len, buf.len());
    let r = uaccess::copy_from_user(buf.as_mut_ptr(), ua, n);
    if r != 0 {
        return Err(r);
    }
    let family = u16::from_le_bytes([buf[0], buf[1]]) as u32;
    if family != socket::AF_UNIX {
        return Err(EAFNOSUPPORT);
    }
    // The address is the path area up to `len - 2` bytes (abstract names end
    // at their first NUL; the rest is padding).
    let plen = len - 2;
    Ok(buf[2..2 + core::cmp::min(plen, 108)].to_vec())
}

pub fn call(args: &Args) -> isize {
    let fd = args.a0 as u32;
    let ua = args.a1;
    let len = args.a2;
    let of = match proc::with(|p| p.fds.get(fd).cloned()) {
        Some(of) => of,
        None => return -EBADF,
    };
    let sk = match of.sock {
        Some(s) => s,
        None => return -ENOTSOCK,
    };
    if sk.borrow().domain == socket::AF_INET {
        return bind_inet(sk, ua, len);
    }
    let path = match read_sockaddr(ua, len) {
        Ok(p) => p,
        Err(e) => return e,
    };
    {
        let mut s = sk.borrow_mut();
        if s.path.is_some() && !s.reuseaddr {
            return -EADDRINUSE;
        }
        s.path = Some(path.clone());
    }
    socket::bind_path(path, sk);
    0
}

/// Bind an AF_INET socket to `ua`/`len` (a `sockaddr_in`). Returns the errno.
fn bind_inet(sk: socket::SockRef, ua: usize, len: usize) -> isize {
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
    let reuse = sk.borrow().reuseaddr;
    if !reuse && socket::lookup_inet(&port).is_some() {
        return -EADDRINUSE;
    }
    let mut laddr = [0u8; 6];
    laddr[..2].copy_from_slice(&port);
    laddr[2..6].copy_from_slice(&buf[4..8]);
    sk.borrow_mut().laddr = Some(laddr);
    socket::bind_inet(port, sk);
    0
}
