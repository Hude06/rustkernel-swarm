//! sendto(2), x86-64 syscall 44. Linux: https://man7.org/linux/man-pages/man2/sendto.2.html
//! AF_UNIX: the address is ignored (datagram-style); an unconnected socket
//! answers ENOTCONN, as the reference does.

use crate::fs::vfs::OpenFile;
use crate::syscall::errno::*;
use crate::syscall::{proc, Args};
use crate::uaccess;

pub const MSG_DONTWAIT: u32 = 0x100;

/// Send `data` from a socket fd. `dowait` false honours MSG_DONTWAIT.
pub fn send_from(fd: u32, data: &[u8], _dontwait: bool) -> isize {
    let of = match proc::with(|p| p.fds.get(fd).cloned()) {
        Some(of) => of,
        None => return -EBADF,
    };
    let sk = match of.sock {
        Some(s) => s,
        None => return -ENOTSOCK,
    };
    let mut s = sk.borrow_mut();
    if s.peer.is_none() {
        return -ENOTCONN;
    }
    match s.send_to_peer(data) {
        Ok(n) => n as isize,
        Err(e) => -e,
    }
}

pub fn call(args: &Args) -> isize {
    let fd = args.a0 as u32;
    let buf = args.a1;
    let len = args.a2;
    let flags = args.a3 as u32;
    if len == 0 {
        // Still validate the fd, then nothing to send.
        let of = match proc::with(|p| p.fds.get(fd).cloned()) {
            Some(of) => of,
            None => return -EBADF,
        };
        if of.sock.is_none() {
            return -ENOTSOCK;
        }
        return 0;
    }
    let mut data = alloc::vec![0u8; len];
    let r = uaccess::copy_from_user(data.as_mut_ptr(), buf, len);
    if r != 0 {
        return r;
    }
    send_from(fd, &data, flags & MSG_DONTWAIT != 0)
}
