//! getsockname(2), x86-64 syscall 51. Linux: https://man7.org/linux/man-pages/man2/getsockname.2.html
//! AF_UNIX: writes the bound address, or family 0 when unbound (as the
//! reference does for a socketpair).

use alloc::vec::Vec;
use crate::fs::socket;
use crate::syscall::errno::*;
use crate::syscall::{proc, Args};
use crate::uaccess;

/// Fill a user sockaddr_un from `path`. Linux copies `min(*addrlen, family+path)`
/// bytes and stores the full length back through `lenp`; the parity generator's
/// addrlen cell starts at 0, so the first call copies nothing (family reads 0)
/// and later calls, seeing the stored length, copy the family.
pub fn write_name(ua: usize, lenp: usize, path: &Option<Vec<u8>>) -> isize {
    let path_len = match path {
        Some(p) => core::cmp::min(p.len(), 108),
        None => 0,
    };
    let full_len = 2 + path_len;
    let mut buf = [0u8; 2 + 108];
    buf[0..2].copy_from_slice(&(socket::AF_UNIX as u16).to_le_bytes());
    if let Some(p) = path {
        buf[2..2 + path_len].copy_from_slice(&p[..path_len]);
    }
    // How many bytes the caller is willing to accept.
    let mut cur = full_len as u32;
    if lenp != 0 {
        let mut l = [0u8; 4];
        let r = uaccess::copy_from_user(l.as_mut_ptr(), lenp, 4);
        if r != 0 {
            return r;
        }
        cur = u32::from_ne_bytes(l);
    }
    let n = core::cmp::min(cur as usize, full_len);
    let r = uaccess::copy_to_user(ua, buf.as_ptr(), n);
    if r != 0 {
        return r;
    }
    if lenp != 0 {
        let r = uaccess::copy_to_user(lenp, (full_len as u32).to_ne_bytes().as_ptr(), 4);
        if r != 0 {
            return r;
        }
    }
    0
}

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
        let laddr = sk.borrow().laddr;
        return write_name_inet(args.a1, args.a2, &laddr);
    }
    let path = sk.borrow().path.clone();
    write_name(args.a1, args.a2, &path)
}

/// Fill a user sockaddr_in from a bound inet address (port bytes + address).
/// Like `write_name`, the stored length governs how much is copied.
pub fn write_name_inet(ua: usize, lenp: usize, laddr: &Option<[u8; 6]>) -> isize {
    let mut buf = [0u8; 8];
    match laddr {
        Some(a) => {
            buf[0] = socket::AF_INET as u8;
            buf[1] = 0;
            buf[2..4].copy_from_slice(&a[..2]);
            buf[4..8].copy_from_slice(&a[2..6]);
        }
        None => buf[0] = 0, // family 0, as for an unbound AF_UNIX socket
    }
    let full_len = 8usize;
    let mut cur = full_len as u32;
    if lenp != 0 {
        let mut l = [0u8; 4];
        let r = uaccess::copy_from_user(l.as_mut_ptr(), lenp, 4);
        if r != 0 {
            return r;
        }
        cur = u32::from_ne_bytes(l);
    }
    let n = core::cmp::min(cur as usize, full_len);
    let r = uaccess::copy_to_user(ua, buf.as_ptr(), n);
    if r != 0 {
        return r;
    }
    if lenp != 0 {
        let r = uaccess::copy_to_user(lenp, (full_len as u32).to_ne_bytes().as_ptr(), 4);
        if r != 0 {
            return r;
        }
    }
    0
}
