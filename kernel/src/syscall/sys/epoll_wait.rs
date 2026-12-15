//! epoll_wait(2), x86-64 syscall 232. Linux: https://man7.org/linux/man-pages/man2/epoll_wait.2.html
//!
//! Waits for events on an epoll instance. The kernel is single-threaded and
//! never blocks, so the timeout is not waited on: ready fds are reported at
//! once, otherwise 0 is returned. Each reported event is 16 bytes: u32
//! events, padding, u64 data.

use alloc::rc::Rc;
use alloc::vec;
use core::cell::RefCell;

use crate::syscall::errno::*;
use crate::syscall::{proc, Args};
use crate::uaccess;

/// Resolve epfd to its epoll instance, or the error Linux would return: an
/// invalid fd is EBADF, a valid fd that is not an epoll instance is EINVAL
/// (Linux's ep_read rejects a file without eventpoll private data).
pub fn epoll_of(epfd: i32) -> Result<Rc<RefCell<crate::fs::vfs::Epoll>>, isize> {
    let u = match proc::with(|p| proc::fd_of(p, epfd as i64)) {
        Ok(u) => u,
        Err(e) => return Err(-e),
    };
    match proc::with(|p| p.fds.get(u).and_then(|of| of.ep.clone())) {
        Some(ep) => Ok(ep),
        None => Err(-EINVAL),
    }
}

/// The shared body of epoll_wait, epoll_pwait and epoll_pwait2.
pub fn wait(epfd: i32, evp: usize, maxevents: i32) -> isize {
    if maxevents <= 0 {
        return -EINVAL;
    }
    let ep = match epoll_of(epfd) {
        Ok(ep) => ep,
        Err(e) => return e,
    };
    let mut out = vec![0u8; maxevents as usize * 16];
    let mut n = 0usize;
    {
        let ep = ep.borrow();
        for it in ep.items.iter() {
            if n == maxevents as usize {
                break;
            }
            let rev = proc::with(|p| match proc::fd_of(p, it.fd as i64) {
                Ok(u) => match p.fds.get(u) {
                    Some(of) => super::poll::events_of(of, it.events as i16) as u32,
                    None => 0,
                },
                Err(_) => 0,
            }) & it.events;
            if rev == 0 {
                continue;
            }
            let off = n * 16;
            let eb = rev.to_ne_bytes();
            out[off] = eb[0];
            out[off + 1] = eb[1];
            out[off + 2] = eb[2];
            out[off + 3] = eb[3];
            let db = it.data.to_ne_bytes();
            out[off + 8..off + 16].copy_from_slice(&db);
            n += 1;
        }
    }
    if uaccess::copy_to_user(evp, out.as_ptr(), out.len()) != 0 {
        return -EFAULT;
    }
    n as isize
}

pub fn call(args: &Args) -> isize {
    wait(args.a0 as i32, args.a1 as usize, args.a2 as i32)
}
