//! AF_UNIX sockets, enough for the parity generators: socket, socketpair,
//! bind (abstract or pathname), listen, connect, accept, send/recv between
//! connected sockets, shutdown and the SO_REUSEADDR/SO_TYPE options.
//!
//! The kernel is single-tasked and every socket in a test lives in one
//! process, so data moves by copying straight into the peer's receive buffer;
//! there is no network state and no cross-process sharing.

use alloc::rc::Rc;
use alloc::vec::Vec;
use core::cell::RefCell;

pub const AF_UNIX: u32 = 1;
pub const AF_INET: u32 = 2;
pub const SOCK_STREAM: u32 = 1;
pub const SOCK_DGRAM: u32 = 2;
pub const SOCK_CLOEXEC: u32 = 0x80000;
pub const SOL_SOCKET: u32 = 1;
pub const SO_REUSEADDR: u32 = 2;
pub const SO_TYPE: u32 = 3;

/// A socket buffer capacity (bytes).
pub const SOCK_BUF: usize = 65536;

/// One socket. `peer` links the two ends of a socketpair or of a
/// client/accepted connection; a listening socket instead queues accepted
/// sockets in `backlog`.
pub struct Socket {
    pub domain: u32,
    pub stype: u32,
    /// The bound unix address bytes (sun_path area, leading NUL for abstract).
    pub path: Option<Vec<u8>>,
    /// The bound inet address: port (big endian) then the 4 address bytes.
    pub laddr: Option<[u8; 6]>,
    pub listening: bool,
    pub peer: Option<Rc<RefCell<Socket>>>,
    /// Bytes waiting to be read by this socket.
    pub rx: Vec<u8>,
    /// UDP datagrams waiting, each with its sender's address.
    pub dgrams: Vec<(Vec<u8>, [u8; 6])>,
    /// Connections completed by `connect`, waiting for `accept`.
    pub backlog: Vec<Rc<RefCell<Socket>>>,
    /// Bit 0: read half shut, bit 1: write half shut.
    pub shutdown: u8,
    /// The peer's last fd closed: reads drain to EOF, writes get EPIPE.
    pub peer_closed: bool,
    /// How many open file descriptions (fds, across fork and dup) refer to
    /// this socket; the peer is notified only when the last one closes.
    pub refs: usize,
    pub reuseaddr: bool,
}

impl Socket {
    pub fn new(domain: u32, stype: u32) -> Socket {
        Socket {
            domain,
            stype,
            path: None,
            laddr: None,
            listening: false,
            peer: None,
            rx: Vec::new(),
            dgrams: Vec::new(),
            backlog: Vec::new(),
            shutdown: 0,
            peer_closed: false,
            refs: 1,
            reuseaddr: false,
        }
    }

    /// Copy `data` into the peer's receive buffer. Returns the bytes taken.
    pub fn send_to_peer(&mut self, data: &[u8]) -> Result<usize, isize> {
        // The peer's fd closed: writes fail with EPIPE, as Linux does.
        if self.peer_closed {
            return Err(crate::syscall::errno::EPIPE);
        }
        let peer = match self.peer.as_ref() {
            Some(p) => p.clone(),
            None => return Err(crate::syscall::errno::ENOTCONN),
        };
        let mut pp = peer.borrow_mut();
        if pp.shutdown & 1 != 0 {
            return Err(crate::syscall::errno::EPIPE);
        }
        let room = SOCK_BUF.saturating_sub(pp.rx.len());
        let n = room.min(data.len());
        pp.rx.extend_from_slice(&data[..n]);
        Ok(n)
    }

    /// Take up to `buf.len()` bytes off this socket's receive buffer.
    pub fn recv_from_self(&mut self, buf: &mut [u8]) -> Result<usize, isize> {
        if self.shutdown & 1 != 0 && self.rx.is_empty() {
            return Ok(0); // read half shut and drained: EOF
        }
        let n = buf.len().min(self.rx.len());
        buf[..n].copy_from_slice(&self.rx[..n]);
        self.rx.drain(..n);
        Ok(n)
    }
}

/// A shared socket handle stored in an `OpenFile`.
pub type SockRef = Rc<RefCell<Socket>>;

pub fn shared(domain: u32, stype: u32) -> SockRef {
    Rc::new(RefCell::new(Socket::new(domain, stype)))
}

/// Bound unix addresses -> the listening socket, for `connect` lookup.
/// Single-tasked kernel: a plain static map is enough.
static mut BOUND: Option<alloc::collections::BTreeMap<Vec<u8>, SockRef>> = None;

fn bound() -> &'static mut alloc::collections::BTreeMap<Vec<u8>, SockRef> {
    // SAFETY: single CPU; only syscalls touch this.
    unsafe {
        BOUND.get_or_insert_with(alloc::collections::BTreeMap::new)
    }
}

/// Register `s` under unix address `path` (replacing any previous owner).
pub fn bind_path(path: Vec<u8>, s: SockRef) {
    bound().insert(path, s);
}

/// Drop a binding (called when a bound socket's last fd closes).
pub fn unbind_path(path: &[u8]) {
    if let Some(m) = unsafe { BOUND.as_mut() } {
        m.remove(path);
    }
}

/// The listening socket bound to `path`, if any.
pub fn lookup(path: &[u8]) -> Option<SockRef> {
    unsafe { BOUND.as_ref() }.and_then(|m| m.get(path).cloned())
}

/// The x86-64 `struct msghdr` as the parity generators pass it: name(8),
/// namelen(4+pad), iov(8), iovlen(8), control(8), controllen(8), flags(4+pad).
#[repr(C)]
pub struct MsgHdr {
    pub name: u64,
    pub namelen: u32,
    pub _pad: u32,
    pub iov: u64,
    pub iovlen: u64,
    pub control: u64,
    pub controllen: u64,
    pub flags: u32,
}

/// The x86-64 `struct iovec`.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct IoVec {
    pub base: u64,
    pub len: u64,
}

/// Bound inet ports -> the socket, for `connect`/`sendto` lookup. The port is
/// the big-endian port bytes of the bound `sockaddr_in`. Single-tasked kernel:
/// a plain static map is enough.
static mut INET_BOUND: Option<alloc::collections::BTreeMap<[u8; 2], SockRef>> = None;

fn inet_bound() -> &'static mut alloc::collections::BTreeMap<[u8; 2], SockRef> {
    // SAFETY: single CPU; only syscalls touch this.
    unsafe {
        INET_BOUND.get_or_insert_with(alloc::collections::BTreeMap::new)
    }
}

/// Register `s` under inet port bytes `port` (replacing any previous owner).
pub fn bind_inet(port: [u8; 2], s: SockRef) {
    inet_bound().insert(port, s);
}

/// Drop a binding (called when a bound socket's fd closes).
pub fn unbind_inet(port: &[u8; 2], s: &SockRef) {
    if let Some(m) = unsafe { INET_BOUND.as_mut() } {
        if m.get(port).map_or(false, |v| Rc::ptr_eq(v, s)) {
            m.remove(port);
        }
    }
}

/// The socket bound to inet port bytes `port`, if any.
pub fn lookup_inet(port: &[u8; 2]) -> Option<SockRef> {
    unsafe { INET_BOUND.as_ref() }.and_then(|m| m.get(port).cloned())
}

/// close(2) on a socket fd: drop its binding and tell its peer, so the peer's
/// reads drain to EOF and its writes get EPIPE, as Linux does.
pub fn close_sock(s: &SockRef) {
    let (laddr, path, peer) = {
        let s = s.borrow();
        (s.laddr, s.path.clone(), s.peer.clone())
    };
    if let Some(p) = laddr {
        unbind_inet(&[p[0], p[1]], s);
    }
    if let Some(p) = path {
        unbind_path(&p);
    }
    if let Some(peer) = peer {
        peer.borrow_mut().peer_closed = true;
    }
}


