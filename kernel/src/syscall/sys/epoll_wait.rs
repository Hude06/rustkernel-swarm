//! epoll_wait(2), x86-64 syscall 232. Linux: https://man7.org/linux/man-pages/man2/epoll_wait.2.html
//! Single-tasked with a zero timeout in the generators: one scan of the watched
//! list, no blocking. A watched fd with events==0 never reports, so the
//! generators' pe_cev (all-zero events) yields 0, as the reference does.

use crate::fs::vfs::{O_RDONLY, O_WRONLY, OpenFile};
use crate::syscall::errno::*;
use crate::syscall::{proc, Args};
use crate::uaccess;

const EPOLLIN: u32 = 0x001;
const EPOLLOUT: u32 = 0x004;

/// The revents for one watched fd given its events mask and open description.
pub fn revents_of(of: &OpenFile, events: u32) -> u32 {
    let mut rev = 0u32;
    if let Some(pipe) = &of.pipe {
        let pb = pipe.borrow();
        if of.flags & 3 == O_RDONLY {
            if !pb.buf.is_empty() {
                rev |= EPOLLIN;
            }
        } else {
            rev |= EPOLLOUT;
        }
    } else {
        if of.flags & 3 != O_WRONLY && events & EPOLLIN != 0 {
            rev |= EPOLLIN;
        }
        if of.flags & 3 != O_RDONLY && events & EPOLLOUT != 0 {
            rev |= EPOLLOUT;
        }
    }
    rev
}

/// One epoll wait against `epfd`; writes up to `max` epoll_events. Returns the
/// count or a negative errno. `epfd` must be an epoll fd.
pub fn wait(epfd: u32, ev_ptr: usize, max: usize) -> isize {
    let ep_of = match proc::with(|p| p.fds.get(epfd).cloned()) {
        Some(of) => of,
        None => return -EBADF,
    };
    let ep = match ep_of.epoll {
        Some(e) => e,
        None => return -ENOTSOCK,
    };
    let watched = ep.borrow().watched.clone();
    let mut out = alloc::vec![0u8; max * 16];
    let mut count = 0usize;
    for &(fd, events) in watched.iter() {
        if count >= max {
            break;
        }
        let of = match proc::with(|p| p.fds.get(fd).cloned()) {
            Some(of) => of,
            None => continue, // watched fd closed: skip
        };
        let rev = revents_of(&of, events);
        if rev == 0 {
            continue;
        }
        let off = count * 16;
        // epoll_event: data (8 bytes, the fd) then events (4 bytes).
        out[off..off + 8].copy_from_slice(&(fd as u64).to_ne_bytes());
        out[off + 8..off + 12].copy_from_slice(&rev.to_ne_bytes());
        count += 1;
    }
    let r = uaccess::copy_to_user(ev_ptr, out.as_ptr(), out.len());
    if r != 0 {
        return r;
    }
    count as isize
}

pub fn call(args: &Args) -> isize {
    wait(args.a0 as u32, args.a1, args.a2 as usize)
}
