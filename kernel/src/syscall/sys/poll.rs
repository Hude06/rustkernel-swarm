//! poll(2), x86-64 syscall 7. Linux: https://man7.org/linux/man-pages/man2/poll.2.html
//!
//! One pass over the fd set: the kernel is single-threaded and never blocks,
//! so the timeout is not waited on. An invalid fd reports POLLNVAL; a pipe
//! read end reports POLLIN when it has buffered bytes, a pipe write end always
//! reports POLLOUT, and other files report the requested input/output events.
//! The return value is the number of fds whose revents is non-zero.

use alloc::vec;

use crate::fs::vfs::{O_RDONLY, O_WRONLY};
use crate::syscall::errno::*;
use crate::syscall::{proc, Args};
use crate::uaccess;

const POLLIN: i16 = 0x001;
const POLLOUT: i16 = 0x004;
const POLLERR: i16 = 0x008;
const POLLHUP: i16 = 0x010;
const POLLNVAL: i16 = 0x020;
const POLLRDNORM: i16 = 0x040;
const POLLWRNORM: i16 = 0x100;

/// Events reported for one fd, given its open description and requested mask,
/// following Linux's pipe_poll/vfs_poll plus do_pollfd's masking: error and
/// hangup bits are always reported, otherwise only the requested events are.
pub fn events_of(of: &crate::fs::vfs::OpenFile, events: i16) -> i16 {
    let mut rev: i16 = 0;
    if let Some(pipe) = &of.pipe {
        let pb = pipe.borrow();
        if of.flags & 3 == O_RDONLY {
            // Pipe read end: readable once bytes are buffered; hangup once
            // the last writer is gone.
            if !pb.buf.is_empty() {
                rev |= POLLIN | POLLRDNORM;
            }
            if pb.writers() == 0 {
                rev |= POLLHUP;
            }
        } else {
            // Pipe write end: always writable (the buffer has room); hangup
            // once the last reader is gone.
            rev |= POLLOUT | POLLWRNORM;
            if pb.readers() == 0 {
                rev |= POLLHUP;
            }
        }
    } else if let Some(sk) = &of.sock {
        // Sockets: readable once data or a datagram is buffered; once the
        // peer closed, Linux reports POLLIN|POLLERR|POLLHUP; otherwise always
        // writable.
        let s = sk.borrow();
        if !s.rx.is_empty() || !s.dgrams.is_empty() || (s.listening && !s.backlog.is_empty()) {
            rev |= POLLIN | POLLRDNORM;
        }
        if s.peer_closed {
            rev |= POLLIN | POLLERR | POLLHUP;
        } else {
            rev |= POLLOUT | POLLWRNORM;
        }
    } else {
        // Regular files and char devices: honour the requested events.
        if of.flags & 3 != O_WRONLY && events & POLLIN != 0 {
            rev |= POLLIN | POLLRDNORM;
        }
        if of.flags & 3 != O_RDONLY && events & POLLOUT != 0 {
            rev |= POLLOUT | POLLWRNORM;
        }
    }
    if rev & (POLLERR | POLLHUP) != 0 {
        rev
    } else {
        rev & events
    }
}

pub fn call(args: &Args) -> isize {
    let ptr = args.a0;
    let nfds = args.a1 as usize;
    if nfds == 0 {
        return 0;
    }
    let mut buf = vec![0u8; nfds * 8];
    if uaccess::copy_from_user(buf.as_mut_ptr(), ptr, buf.len()) != 0 {
        return -EFAULT;
    }
    let mut count = 0isize;
    for i in 0..nfds {
        let off = i * 8;
        let fd = i32::from_ne_bytes([buf[off], buf[off + 1], buf[off + 2], buf[off + 3]]) as i64;
        let events = i16::from_ne_bytes([buf[off + 4], buf[off + 5]]);
        let revents = match proc::with(|p| proc::fd_of(p, fd)) {
            Ok(u) => proc::with(|p| {
                let of = p.fds.get(u).unwrap();
                events_of(of, events)
            }),
            Err(_) => POLLNVAL,
        };
        // An invalid fd reports POLLNVAL, which counts towards the return
        // value like any other revents bit (Linux's do_pollfd).
        if revents != 0 {
            count += 1;
        }
        let rb = revents.to_ne_bytes();
        buf[off + 6] = rb[0];
        buf[off + 7] = rb[1];
    }
    if uaccess::copy_to_user(ptr, buf.as_ptr(), buf.len()) != 0 {
        return -EFAULT;
    }
    count
}
