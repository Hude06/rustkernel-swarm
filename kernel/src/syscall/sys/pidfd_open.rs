//! pidfd_open(2), x86-64 syscall 434. Linux: https://man7.org/linux/man-pages/man2/pidfd_open.2.html
//!
//! Returns an fd referring to the process with this pid. Only the calling
//! process's own pid is accepted here (/init is 1); an unknown pid is -ESRCH
//! and an invalid flag is -EINVAL.

use crate::fs::vfs::{EvKind, EventSrc};
use crate::syscall::errno::*;
use crate::syscall::{proc, Args};
use alloc::rc::Rc;
use core::cell::RefCell;

pub fn call(args: &Args) -> isize {
    let pid = args.a0 as i32;
    let flags = args.a1 as u32;
    if flags != 0 {
        return -EINVAL;
    }
    if pid != crate::task::current_pid() as i32 {
        return -ESRCH;
    }
    let src = Rc::new(RefCell::new(EventSrc {
        kind: EvKind::Pidfd,
        counter: pid as u64,
        sem: false,
        mask: 0,
        next_wd: 1,
        wds: alloc::vec::Vec::new(),
        msgs: alloc::vec::Vec::new(),
    }));
    let of = crate::fs::vfs::OpenFile::new_event_src(EvKind::Pidfd, 0, src);
    proc::with(|p| p.fds.insert(of) as isize)
}
