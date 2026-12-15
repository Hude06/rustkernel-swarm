//! bind(2), x86-64 syscall 49. Linux: https://man7.org/linux/man-pages/man2/bind.2.html
//! AF_UNIX only: pathname or abstract (leading NUL) addresses.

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
    let path = match read_sockaddr(ua, len) {
        Ok(p) => p,
        Err(e) => return e,
    };
    let of = match proc::with(|p| p.fds.get(fd).cloned()) {
        Some(of) => of,
        None => return -EBADF,
    };
    let sk = match of.sock {
        Some(s) => s,
        None => return -ENOTSOCK,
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
