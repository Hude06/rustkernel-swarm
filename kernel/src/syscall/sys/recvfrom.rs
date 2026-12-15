//! recvfrom(2), x86-64 syscall 45. Linux: https://man7.org/linux/man-pages/man2/recvfrom.2.html
//! AF_UNIX: the address is ignored. An unconnected socket answers EINVAL, as
//! the reference does. AF_INET: a UDP datagram is taken whole (boundaries
//! preserved) and its sender's address written to the user sockaddr when
//! given; a stream socket drains to EOF once the peer closed.

use crate::fs::socket::{self, SockRef};
use crate::fs::vfs::{O_NONBLOCK, OpenFile};
use crate::syscall::errno::*;
use crate::syscall::{proc, Args};
use crate::uaccess;

pub const MSG_DONTWAIT: u32 = 0x100;

/// Receive into `buf` from a socket fd. Returns bytes read or a negative errno.
/// `addr`/`addr_len` receive the sender's `sockaddr_in` for AF_INET UDP.
pub fn recv_into(fd: u32, buf: &mut [u8], dontwait: bool, addr: usize, addr_len: usize) -> isize {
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
    if sk.borrow().domain == socket::AF_INET && sk.borrow().stype == socket::SOCK_DGRAM {
        return recv_inet(sk, buf, dontwait, addr, addr_len);
    }
    let mut s = sk.borrow_mut();
    if s.peer.is_none() {
        return -EINVAL; // unconnected: the reference answers EINVAL here
    }
    if s.rx.is_empty() && s.shutdown & 1 == 0 && !s.peer_closed {
        if dontwait || of.flags & O_NONBLOCK != 0 {
            return -EAGAIN;
        }
        loop {
            crate::task::yield_now();
            if !s.rx.is_empty() || s.shutdown & 1 != 0 || s.peer_closed {
                break;
            }
        }
    }
    if s.rx.is_empty() && (s.shutdown & 1 != 0 || s.peer_closed) {
        return 0; // drained and the peer is gone: EOF
    }
    match s.recv_from_self(buf) {
        Ok(n) => n as isize,
        Err(e) => -e,
    }
}

/// Receive one UDP datagram from `sk`, writing its sender's address out.
fn recv_inet(sk: SockRef, buf: &mut [u8], dontwait: bool, addr: usize, addr_len: usize) -> isize {
    let mut s = sk.borrow_mut();
    if s.dgrams.is_empty() {
        if dontwait {
            return -EAGAIN;
        }
        loop {
            crate::task::yield_now();
            if !s.dgrams.is_empty() {
                break;
            }
        }
    }
    let (data, from) = s.dgrams.remove(0);
    let n = buf.len().min(data.len());
    buf[..n].copy_from_slice(&data[..n]);
    if addr != 0 && addr_len >= 8 {
        let mut sa = [0u8; 8];
        sa[0] = socket::AF_INET as u8;
        sa[1] = 0;
        sa[2..4].copy_from_slice(&from[..2]);
        sa[4..8].copy_from_slice(&from[2..6]);
        if uaccess::copy_to_user(addr, sa.as_ptr(), 8) != 0 {
            return -EFAULT;
        }
    }
    n as isize
}

pub fn call(args: &Args) -> isize {
    let fd = args.a0 as u32;
    let buf = args.a1;
    let len = args.a2;
    let flags = args.a3 as u32;
    let mut data = alloc::vec![0u8; len];
    let n = recv_into(fd, &mut data, flags & MSG_DONTWAIT != 0, args.a4, args.a5);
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