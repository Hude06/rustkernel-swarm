//! fanotify_mark(2), x86-64 syscall 301. Linux: https://man7.org/linux/man-pages/man2/fanotify_mark.2.html
//!
//! Adds or removes a mark on `pathname` for the fanotify instance `fd`.
//! The filesystem fd argument is accepted and ignored (no delivery yet);
//! an unknown fd is EBADF and a missing path ENOENT, like Linux.

use crate::fs::vfs;
use crate::syscall::{errno::*, proc, Args};
use super::fanotify_init::FAN_INIT_EVENTS;

/// FAN_MARK_* flag bits fanotify_mark accepts.
const FAN_MARK_FLAGS: u32 = 0x1 | 0x2 | 0x4 | 0x8 | 0x10 | 0x20 | 0x40 | 0x80 | 0x100;

pub fn call(args: &Args) -> isize {
    let fd = args.a0 as i64;
    let flags = args.a1 as u32;
    let mask = args.a2 as u32;
    let path_ptr = args.a4;
    if flags & !FAN_MARK_FLAGS != 0 {
        return -EINVAL;
    }
    if mask & !FAN_INIT_EVENTS != 0 {
        return -EINVAL;
    }
    let path = match proc::user_path(path_ptr) {
        Ok(s) => s,
        Err(e) => return e,
    };
    proc::with(|p| -> isize {
        let u = match proc::fd_of(p, fd) {
            Ok(u) => u,
            Err(e) => return -e,
        };
        let of = p.fds.get(u).unwrap();
        let is_fan = matches!(of.special, Some(ref s) if matches!(*s.borrow(), crate::fs::vfs::Special::Fanotify { .. }));
        if !is_fan {
            return -EINVAL;
        }
        let full = proc::absolute(p, &path);
        match vfs::resolve_e(&p.root, &full) {
            Ok(_) => 0,
            Err(e) => e,
        }
    })
}
