//! inotify_add_watch(2), x86-64 syscall 254. Linux: https://man7.org/linux/man-pages/man2/inotify_add_watch.2.html
//!
//! Watches a path on an inotify instance; watch descriptors number from 1.

use crate::fs::vfs::EvKind;
use crate::syscall::{errno::*, proc, Args};

/// Every mask bit Linux's inotify_add_watch accepts.
const IN_MASK_VALID: u32 = 0x00003fff
    | 0x01000000
    | 0x02000000
    | 0x04000000
    | 0x08000000
    | 0x10000000
    | 0x20000000
    | 0x40000000
    | 0x80000000;

pub fn call(args: &Args) -> isize {
    let fd = args.a0 as i32 as i64;
    let path_ptr = args.a1;
    let mask = args.a2 as u32;
    if mask == 0 || mask & !IN_MASK_VALID != 0 {
        return -EINVAL;
    }
    let path = match proc::user_path(path_ptr) {
        Ok(p) => p,
        Err(e) => return -e,
    };
    let u = match proc::with(|p| proc::fd_of(p, fd)) {
        Ok(u) => u,
        Err(e) => return -e,
    };
    // The fd must be an inotify instance and the path must exist.
    let check = proc::with(|p| {
        let of = p.fds.get(u).unwrap();
        if of.ev.as_ref().map(|ev| ev.borrow().kind != EvKind::Inotify).unwrap_or(true) {
            return Err(-EINVAL);
        }
        crate::fs::vfs::resolve_e(&p.root, &path).map_err(|e| -e)
    });
    if let Err(e) = check {
        return e;
    }
    proc::with(|p| {
        if let Some(of) = p.fds.get(u) {
            if let Some(ev) = &of.ev {
                let mut e = ev.borrow_mut();
                let wd = e.next_wd;
                e.next_wd += 1;
                e.wds.push(wd);
                wd
            } else {
                -EINVAL as i32
            }
        } else {
            -EBADF as i32
        }
    }) as isize
}
