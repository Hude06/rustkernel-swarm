//! epoll_ctl(2), x86-64 syscall 233. Linux: https://man7.org/linux/man-pages/man2/epoll_ctl.2.html
//!
//! Adds (EPOLL_CTL_ADD=1), removes (EPOLL_CTL_DEL=2) or modifies
//! (EPOLL_CTL_MOD=3) a watched fd on an epoll instance. The event struct is
//! 16 bytes: u32 events, padding, u64 data.

use alloc::rc::Rc;
use core::cell::RefCell;

use crate::syscall::errno::*;
use crate::syscall::{proc, Args};
use crate::uaccess;

const EPOLL_CTL_ADD: u32 = 1;
const EPOLL_CTL_DEL: u32 = 2;
const EPOLL_CTL_MOD: u32 = 3;

/// Resolve epfd to its epoll instance, or the error Linux would return.
fn epoll_of(epfd: i32) -> Result<Rc<RefCell<crate::fs::vfs::Epoll>>, isize> {
    let u = match proc::with(|p| proc::fd_of(p, epfd as i64)) {
        Ok(u) => u,
        Err(e) => return Err(-e),
    };
    match proc::with(|p| p.fds.get(u).and_then(|of| of.ep.clone())) {
        Some(ep) => Ok(ep),
        None => Err(-ENOTDIR),
    }
}

pub fn call(args: &Args) -> isize {
    let epfd = args.a0 as i32;
    let op = args.a1 as u32;
    let fd = args.a2 as i32;
    let evp = args.a3 as usize;
    let ep = match epoll_of(epfd) {
        Ok(ep) => ep,
        Err(e) => return e,
    };
    if op != EPOLL_CTL_ADD && op != EPOLL_CTL_DEL && op != EPOLL_CTL_MOD {
        return -EINVAL;
    }
    // ADD and MOD need a valid event pointer; DEL may pass NULL.
    let mut ev = [0u8; 16];
    if op != EPOLL_CTL_DEL {
        if uaccess::copy_from_user(ev.as_mut_ptr(), evp, 16) != 0 {
            return -EFAULT;
        }
    }
    let events = u32::from_ne_bytes([ev[0], ev[1], ev[2], ev[3]]);
    let data = u64::from_ne_bytes([ev[8], ev[9], ev[10], ev[11], ev[12], ev[13], ev[14], ev[15]]);
    let mut ep = ep.borrow_mut();
    match op {
        EPOLL_CTL_ADD => {
            // The watched fd must exist and must not be the epoll fd itself.
            if proc::with(|p| proc::fd_of(p, fd as i64)).is_err() {
                return -EBADF;
            }
            if fd == epfd {
                return -ELOOP;
            }
            if ep.items.iter().any(|it| it.fd == fd) {
                return -EEXIST;
            }
            ep.items.push(crate::fs::vfs::EpollItem { fd, events, data });
            0
        }
        EPOLL_CTL_MOD => match ep.items.iter().position(|it| it.fd == fd) {
            Some(i) => {
                ep.items[i].events = events;
                ep.items[i].data = data;
                0
            }
            None => -ENOENT,
        },
        _ => match ep.items.iter().position(|it| it.fd == fd) {
            Some(i) => {
                ep.items.remove(i);
                0
            }
            None => -ENOENT,
        },
    }
}
