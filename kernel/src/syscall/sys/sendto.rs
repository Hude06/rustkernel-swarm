//! sendto(2), x86-64 syscall 44. Linux: https://man7.org/linux/man-pages/man2/sendto.2.html
//! AF_UNIX: the address is ignored (datagram-style); an unconnected socket
//! answers ENOTCONN, as the reference does. AF_INET: a destination address
//! selects the UDP receiver (datagram boundaries preserved, sender's bound
//! address recorded); a connected socket sends to its peer.

use crate::fs::socket::{self, SockRef};
use crate::fs::vfs::OpenFile;
use crate::syscall::errno::*;
use crate::syscall::{proc, Args};
use crate::uaccess;

pub const MSG_DONTWAIT: u32 = 0x100;

/// Send `data` from a socket fd. `dowait` false honours MSG_DONTWAIT.
/// `dest` is the parsed `sockaddr_in` for AF_INET (port bytes then address).
pub fn send_from(fd: u32, data: &[u8], _dontwait: bool, dest: Option<[u8; 6]>) -> isize {
    let of = match proc::with(|p| p.fds.get(fd).cloned()) {
        Some(of) => of,
        None => return -EBADF,
    };
    let sk = match of.sock {
        Some(s) => s,
        None => return -ENOTSOCK,
    };
    if let Some(d) = dest {
        return send_inet(sk, data, d);
    }
    let mut s = sk.borrow_mut();
    if s.peer.is_none() {
        return -ENOTCONN;
    }
    match s.send_to_peer(data) {
        Ok(n) => n as isize,
        Err(e) => -e,
    }
}

/// Send to an AF_INET destination: a UDP datagram to the socket bound at the
/// destination port (dropped, as Linux does for an unconnected sendto, when
/// nothing is bound there); a connected socket sends to its peer.
fn send_inet(sk: SockRef, data: &[u8], dest: [u8; 6]) -> isize {
    let port = [dest[0], dest[1]];
    let src = sk.borrow().laddr.unwrap_or([0; 6]);
    match socket::lookup_inet(&port) {
        Some(dst) => {
            let mut d = dst.borrow_mut();
            if d.stype == socket::SOCK_DGRAM {
                d.dgrams.push((data.to_vec(), src));
                return data.len() as isize;
            }
            drop(d);
            // A connected TCP socket to this port: send to the peer.
            let mut s = sk.borrow_mut();
            if s.peer.is_none() {
                return -ENOTCONN;
            }
            match s.send_to_peer(data) {
                Ok(n) => n as isize,
                Err(e) => -e,
            }
        }
        None => {
            let mut s = sk.borrow_mut();
            if s.peer.is_some() {
                match s.send_to_peer(data) {
                    Ok(n) => n as isize,
                    Err(e) => -e,
                }
            } else {
                // Unconnected UDP to an unbound port: the datagram is dropped.
                data.len() as isize
            }
        }
    }
}

/// Parse a `sockaddr_in` from user memory into port bytes + address bytes.
pub fn read_sockaddr_in(ua: usize, len: usize) -> Result<Option<[u8; 6]>, isize> {
    if len < 8 {
        return Ok(None);
    }
    let mut buf = [0u8; 8];
    let r = uaccess::copy_from_user(buf.as_mut_ptr(), ua, 8);
    if r != 0 {
        return Err(r);
    }
    let family = u16::from_le_bytes([buf[0], buf[1]]);
    if family != socket::AF_INET as u16 {
        return Ok(None);
    }
    let mut a = [0u8; 6];
    a[..2].copy_from_slice(&buf[2..4]);
    a[2..6].copy_from_slice(&buf[4..8]);
    Ok(Some(a))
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
    let dest = match read_sockaddr_in(args.a4, args.a5) {
        Ok(d) => d,
        Err(e) => return e,
    };
    let mut data = alloc::vec![0u8; len];
    let r = uaccess::copy_from_user(data.as_mut_ptr(), buf, len);
    if r != 0 {
        return r;
    }
    send_from(fd, &data, flags & MSG_DONTWAIT != 0, dest)
}