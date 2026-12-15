//! recvfrom(2), x86-64 syscall 45. Linux: https://man7.org/linux/man-pages/man2/recvfrom.2.html
//! AF_UNIX: the address is ignored. An unconnected socket answers EINVAL,
//! as the reference does.

use crate::fs::vfs::{O_NONBLOCK, OpenFile};
use crate::syscall::errno::*;
use crate::syscall::{proc, Args};
use crate::uaccess;

pub const MSG_DONTWAIT: u32 = 0x100;

/// Receive into `buf` from a socket fd. Returns bytes read or a negative errno.
pub fn recv_into(fd: u32, buf: &mut [u8], dontwait: bool) -> isize {
    let of = match proc::with(|p| p.fds.get(fd).cloned()) {
        Some(of) => of,
        None => return -EBADF,
    };
    let sk = match of.sock {
        Some(s) => s,
        None => return -ENOTSOCK,
    };
    if buf.is_empty() {
        return 0;
    }
    let mut s = sk.borrow_mut();
    if s.peer.is_none() {
        return -EINVAL; // unconnected: the reference answers EINVAL here
    }
    if s.rx.is_empty() && s.shutdown & 1 == 0 {
        if dontwait || of.flags & O_NONBLOCK != 0 {
            return -EAGAIN;
        }
        loop {
            crate::task::yield_now();
            if !s.rx.is_empty() || s.shutdown & 1 != 0 {
                break;
            }
        }
    }
    match s.recv_from_self(buf) {
        Ok(n) => n as isize,
        Err(e) => -e,
    }
}

pub fn call(args: &Args) -> isize {
    let fd = args.a0 as u32;
    let buf = args.a1;
    let len = args.a2;
    let flags = args.a3 as u32;
    let mut data = alloc::vec![0u8; len];
    let n = recv_into(fd, &mut data, flags & MSG_DONTWAIT != 0);
    match n {
        n if n >= 0 => {
            let r = uaccess::copy_to_user(buf, data.as_ptr(), n as usize);
            if r != 0 {
                return r;
            }
            n
        }
        e => e,
    }
}
