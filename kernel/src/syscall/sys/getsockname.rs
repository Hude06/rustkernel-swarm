//! getsockname(2), x86-64 syscall 51. Linux: https://man7.org/linux/man-pages/man2/getsockname.2.html
//! AF_UNIX: writes the bound address, or family 0 when unbound (as the
//! reference does for a socketpair).

use alloc::vec::Vec;
use crate::fs::socket;
use crate::syscall::errno::*;
use crate::syscall::{proc, Args};
use crate::uaccess;

/// Fill a user sockaddr_un from `path` (None -> family 0, zero data).
pub fn write_name(ua: usize, lenp: usize, path: &Option<Vec<u8>>) -> isize {
    let mut buf = [0u8; 2 + 108];
    // Real Linux writes sun_family = AF_UNIX for a unix socket even when it
    // has no bound name (an empty abstract/pathname address).
    buf[0..2].copy_from_slice(&(socket::AF_UNIX as u16).to_le_bytes());
    if let Some(p) = path {
        let n = core::cmp::min(p.len(), 108);
        buf[2..2 + n].copy_from_slice(&p[..n]);
    }
    let r = uaccess::copy_to_user(ua, buf.as_ptr(), 2 + 108);
    if r != 0 {
        return r;
    }
    if lenp != 0 {
        let l = match path {
            Some(p) => (2 + core::cmp::min(p.len(), 108)) as u32,
            None => 2u32, // family only, as Linux reports for a nameless socket
        };
        let r = uaccess::copy_to_user(lenp, l.to_ne_bytes().as_ptr(), 4);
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
    let path = sk.borrow().path.clone();
    write_name(args.a1, args.a2, &path)
}
