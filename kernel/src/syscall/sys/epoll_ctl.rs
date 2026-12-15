//! epoll_ctl(2), x86-64 syscall 233. Linux: https://man7.org/linux/man-pages/man2/epoll_ctl.2.html
//! ADD(1)/DEL(2)/MOD(3) on an epoll instance's watched-fd list.

use crate::syscall::errno::*;
use crate::syscall::{proc, Args};
use crate::uaccess;

const EPOLL_CTL_ADD: u32 = 1;
const EPOLL_CTL_DEL: u32 = 2;
const EPOLL_CTL_MOD: u32 = 3;

pub fn ctl(epfd: u32, op: u32, fd: i32, event_ptr: usize) -> isize {
    if op != EPOLL_CTL_ADD && op != EPOLL_CTL_DEL && op != EPOLL_CTL_MOD {
        return -EINVAL;
    }
    let ep_of = match proc::with(|p| p.fds.get(epfd).cloned()) {
        Some(of) => of,
        None => return -EBADF,
    };
    let ep = match ep_of.epoll {
        Some(e) => e,
        None => return -ENOTSOCK,
    };
    // The event mask lives at offset 8 of the 16-byte epoll_event.
    let mut ev = [0u8; 4];
    let r = uaccess::copy_from_user(ev.as_mut_ptr(), event_ptr + 8, 4);
    if r != 0 {
        return r;
    }
    let events = u32::from_ne_bytes(ev);
    let mut ep = ep.borrow_mut();
    match op {
        EPOLL_CTL_DEL => {
            ep.watched.retain(|&(f, _)| f != fd as u32);
            0
        }
        _ => {
            // ADD/MOD: the target fd must exist.
            if proc::with(|p| p.fds.get(fd as u32).is_none()) {
                return -EBADF;
            }
            match ep.watched.iter().position(|&(f, _)| f == fd as u32) {
                Some(i) => ep.watched[i].1 = events,
                None => ep.watched.push((fd as u32, events)),
            }
            0
        }
    }
}

pub fn call(args: &Args) -> isize {
    ctl(args.a0 as u32, args.a1 as u32, args.a2 as i32, args.a3)
}
